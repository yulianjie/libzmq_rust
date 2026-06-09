# libzmq → Rust 迁移方案 (plan.md)

> 目标：将 `c:\Users\jack\Desktop\github\libzmq`（libzmq v4.3.5+69，ZeroMQ C++ 实现）完整迁移为纯 Rust 实现，产出可执行/可链接产物 **`libzmq_rust`**，把 `tests/` 下的全部用例转成 Rust 测试并全部通过，性能 ≥ C++ 版本的 95%，首方（first-party）`unsafe` 代码占比 < 10%。
>
> 本方案基于对 C++ 源码的逐子系统深度勘察（281 个源文件 / ~50K LOC、142 个测试文件、8 个 perf 基准、7 个白盒单测）整理而成，给出**可执行的、自底向上的分阶段实施路径**、关键架构决策（含被否决的备选）、`unsafe` 预算与性能门禁的量化测量方法，以及完整的测试与平台门控矩阵。

---

## 0. 结论先行（TL;DR）

| 维度 | 结论 |
|---|---|
| **可行性** | 可行。libzmq 本质上已是一套**手写的 actor 系统**（`object_t` 消息传递、`ypipe` 无锁 SPSC 队列、`signaler` 唤醒、`own_t` 监督树），其大量手工机制在 Rust 中能映射到标准设施（channel / `Arc` / `Drop` / enum），结构性地降低复杂度与 `unsafe`。 |
| **并发模型** | **忠实复刻同步「线程-每-反应堆」模型**（`std::thread` + 每线程一个 reactor），**不使用 tokio/async**。这是同时满足「语义一致 + 性能 ≥95% + `unsafe` 低」的唯一稳妥路径。 |
| **Poller** | 抽象出内部 `Poller` trait；首选 **`mio`**（epoll/kqueue/IOCP-wepoll 全平台一致），若 Windows 基准未达 95% 再切 `polling`（smol-rs）。 |
| **消息类型 `msg_t`** | 保留受控 `#[repr(C)] union` 以维持 VSM 小消息内联零分配（性能关键），隔离在 `zmq-msg` crate；**不**用安全 tagged-enum（会让小消息堆分配、且无法压到 64 字节）。 |
| **无锁管道** | 双层：命令邮箱用 `crossbeam-channel`；session↔socket 的 `pipe_t` 忠实移植 `ypipe`（独有的 incomplete-item / reader-asleep 唤醒语义），隔离在单一 `unsafe` 模块，用 `loom`+`Miri` 验证。 |
| **C ABI** | 产出 `cdylib`+`staticlib`，导出全部 106 个 `zmq_*`，使**现有 C 测试可直接链接**做兼容性对拍；可执行文件 `libzmq_rust` 为诊断/proxy/echo 演示 bin。 |
| **CURVE 加密** | `crypto_box`（RustCrypto，`SalsaBox`=X25519+XSalsa20-Poly1305，正是 CurveZMQ 原语，Cure53 审计）；Z85 自实现（~40 行，字节级一致）。 |
| **`unsafe` 预算** | 结构性达标：`unsafe` 仅允许出现在 `zmq-msg`/`zmq-sys`/`zmq-capi` 三个小 crate；`zmq-core`（业务主体）`#![forbid(unsafe_code)]`。预估首方 `unsafe` ≈ **3–6%**。 |
| **范围裁剪** | v1 实现：tcp/ipc/inproc/udp + NULL/PLAIN/CURVE + 全部 socket 类型（draft 走 feature）。延后/特性门控：ws/wss、GSSAPI；**不做**（Windows 目标）：PGM/NORM 多播、TIPC、VMCI、VSOCK。 |
| **工作量** | 量级评估见 [§10](#10-分阶段实施计划milestones)。整体属于「多人月」级别的大型重写工程。 |

---

## 1. 现状勘察（被迁移对象的事实）

### 1.1 规模
- 源码：`src/` 281 文件，**~50,442 LOC**（36,299 `.cpp` + 14,143 `.hpp`）。
- 公共 API：`include/zmq.h`（788 行），**106 个** `ZMQ_EXPORT zmq_*` 函数；**21 种** socket 类型（稳定 0–11 + draft 12–20）。
- 最大文件：`socket_base.cpp`(2218)、`zmq.cpp`(1827)、`options.cpp`(1422)、`ws_engine.cpp`(1059)、`ip.cpp`(980)、`ctx.cpp`(886)。
- 测试：`tests/` **142 个** `test_*.cpp`（其中 **12 个** `*_fuzzer.cpp`），4 个 `testutil_*.cpp` 辅助；`unittests/` **7 个**白盒单测；`perf/` **8 个**基准（7 网络 + 1 radix 微基准）。
- 外部依赖：`external/{unity, wepoll, sha1}`；CURVE 依赖 libsodium（`sodium.h`）。

### 1.2 核心架构（C++ 原貌）
- **Actor / 命令传递**：所有跨线程对象继承 `object_t`，通过 `send_*`/`process_command()`（21 路 `switch`）+ `command_t`（带 union 载荷的消息）在线程间通信。
- **无锁 SPSC**：`ypipe_t<T,N>`（单一原子指针 `_c` 作为唯一竞争点，每批一次 CAS）+ `yqueue_t`（分块、单备用块回收，稳态零分配）。
- **上下文 `ctx_t`**：启动 N 个 I/O 线程 + 1 个 reaper 线程；`_slots[tid]` 路由邮箱（slot 0=term，1=reaper，2..=I/O，余=socket）；inproc 端点注册与配对。
- **监督树 `own_t`**：父子 `launch_child`/`term_req`/`term_ack` + seqnum 门控的终止协议（手写的「无在途消息引用已释放对象」证明——Rust 用所有权 + `Drop` 天然获得）。
- **消息 `msg_t`**：64 字节 union（VSM 内联 ≤33 字节 / LMSG 堆 + 原子引用计数 / CMSG 常量 / 零拷贝 ZCMSG / delimiter / join / leave）。
- **引擎/会话**：`session_base_t`（持内存管道）↔ `*_engine`（持 fd、编解码器、安全机制）通过成员函数指针状态机 `_next_msg`/`_process_msg` 推进；ZMTP v1/v2/v3/v3.1 握手字节级精确。
- **Poller**：编译期单选 epoll/kqueue/select/poll/devpoll/pollset（Windows 用 `wepoll` 或 `select`）。
- **安全**：`mechanism_t` 派生 NULL/PLAIN/CURVE/GSSAPI + ZAP（RFC 27）认证；CURVE = CurveZMQ（RFC 26）。

---

## 2. 验收标准（Definition of Done）

1. **功能**：`tests/` 中所有**适用于 Windows 目标**的用例（见 [§9 平台门控矩阵](#92-平台特性门控矩阵)）转为 Rust 测试且 `cargo test` 全绿；其余平台专属用例按 `#[cfg]`/feature 门控保留，可在对应平台运行。
2. **性能**：`inproc_thr`/`inproc_lat`/`local_thr`/`local_lat`（以及可选 CURVE 吞吐、`proxy_thr`、`radix` 微基准）在固定基准机上 **Rust/C++ ≥ 0.95**，CI 硬门禁。
3. **`unsafe` 占比**：首方 `unsafe` 行数 / 首方非测试非注释 LOC **< 10%**（目标 6%），CI 脚本 + `#![forbid(unsafe_code)]` 双重保证。
4. **产物**：`libzmq_rust`（bin）+ `libzmq_rust.{dll,lib}`/`.a`（C ABI，`cdylib`+`staticlib`），导出与 `zmq.h` 一致的符号与 ABI。
5. **质量**：`clippy -D warnings` 通过；`zmq-msg`/`zmq-sys` 过 `cargo miri test`；无锁管道过 `loom` 模型检查。

---

## 3. 关键架构决策（ADR）

> 以下决策在勘察中存在 agent 间分歧，此处给出**明确取舍与理由**，作为整个实现的基线。

### ADR-1：并发模型 = 同步「线程-每-反应堆」（否决 tokio/async）
- **决定**：每个 I/O 线程 = 一个 `std::thread` 拥有独占的一个 reactor（`mio::Poll`）；socket 句柄归创建线程所有（`!Send`，由类型系统强制 ZMQ 的「socket 非线程安全」契约）；reaper 独立线程；线程间只经命令通道通信。
- **理由**：libzmq 的正确性建立在「对象线程亲和 + 无锁 SPSC 命令传递 + 每 I/O 线程自持 poller 并把自己的 mailbox fd 注册进去」之上。tokio 的 work-stealing 要求 future `Send + 'static`，与线程亲和的 `!Send` 对象**正面冲突**；要忠实就得用 `LocalSet`/per-core 手搓，反而在一个相反范式之上重建 libzmq 架构，徒增调度层、危及 95% 性能门禁，且 tokio 底层仍是 mio（无 Windows 收益）。
- **保留的 async 洞见**：引擎/编解码写成 **sans-io 状态机**（喂字节→出消息，内部不做 I/O、不 `await`），由同步 reactor 驱动——既可字节级单测，又无 runtime 开销。

### ADR-2：Poller 后端 = `Poller` trait + 默认 `mio`（备选 `polling`）
- **决定**：内部定义 `trait Poller`（镜像 `poller_t`：`add_fd`/`set_pollin|out`/`wait`/timers）。默认实现用 `mio`（一线程一 `Poll`，Unix=epoll/kqueue、Windows=IOCP-over-AFD）。
- **分歧与处置**：部分勘察建议 `polling`（smol-rs，纯 Rust wepoll/AFD，避免 mio 在 Windows 的 IOCP→readiness 中转缓冲拷贝）。处置：**以基准说话**——先上 mio（生态最成熟、majority 推荐），把 Windows `local_thr`/`local_lat` 作为早期信号；若未达 95%，因后端在 trait 之后，可平滑切换到 `polling`。
- **收益**：删除 `epoll/select/poll/kqueue/devpoll/pollset/wepoll` ~3700 LOC 的 per-OS 实现，`poll_entry_t*` 塞进内核 userdata、retired-fd 延迟删除等最难移植/最易 UB 的两个 C 模式直接消失（`slab::Slab<FdEntry>` + `Token` 取代裸指针；借用检查器强制「循环外集中删除」）。

### ADR-3：`msg_t` = 受控 `#[repr(C)] union`（隔离在 `zmq-msg`，否决安全 enum）
- **决定**：保留 64 字节 union 以维持 VSM 小消息内联（零堆分配）；引用计数内容用 `Arc<Content>` / `bytes::Bytes`；外部 free 回调（`zmq_msg_init_data` 的 `ffn`）建模为 `enum Backing{ Vsm, Heap(Arc<[u8]>), Arena{arena:Arc<Arena>,off,len}, ExternC{ptr,len,ffn,hint} }`，仅 `ExternC` 的 `Drop` 是 `unsafe`（~10–20 行）。整个 union 访问封在 `zmq-msg` crate，对外只暴露安全 API（`data()->&[u8]` 等）。
- **理由**：VSM 的存在就是为避免每条小消息一次 malloc/free，而小帧主导大量 ZMQ 工作负载——安全 enum 要么 box 小消息（破坏 95% 性能），要么撑过 64 字节失去 cache 行局部性（Rust 无法把大内联缓冲与多个小数据变体合并进一个 cache 行）。`Arc` 的原子增减与 `atomic_counter_t` 同质，零代价。

### ADR-4：无锁队列 = 双层（mailbox=crossbeam，pipe=忠实移植 ypipe）
- **决定**：
  - **命令邮箱**（`command_t`）：用 `crossbeam-channel`（MPSC，自带「读者休眠才唤醒」优化），删除大量手写同步。
  - **消息管道** `pipe_t`（session↔socket）：**忠实移植** `ypipe`/`yqueue`，因其有 `unwrite`/incomplete-item/「flush 返回 false 即需唤醒休眠读者」等 crossbeam/rtrb 不暴露的独有语义，且与 mailbox/signaler 紧耦合。把全部 `unsafe` 关进一个 ~150–200 LOC 模块，对外只给安全的 `Producer{write,flush}`/`Consumer{read,check_read}`（各自 `Send` 非 `Sync`，由 `split()` 构造），内存序严格对齐 C++（`AcqRel`/`Acquire`），用 `loom` + `Miri`/TSan 验证。
  - conflate 模式：移植 `dbuffer`（`Mutex<Option<Msg>>` + `try_lock` 有损写）。
- **理由**：mailbox 处用现成 channel 收益大、风险低；pipe 处的微妙语义与稳态零分配是吞吐命脉，值得唯一一处「自写优于 crossbeam」。

### ADR-5：错误模型
- 核心返回 `Result<T, ZmqError>`（`thiserror`，`#[repr(i32)]` 映射 `EAGAIN/ETERM/EFSM/EINVAL/ENOTSOCK/EHOSTUNREACH/...`）；`lb_t` 的 `-2` 丢弃语义建模为独立错误变体。仅在 C ABI 边界把 `Result` 转成 `-1/0/NULL` + 线程局部 `errno`。`zmq_assert`（不变量/OOM 致命）→ `debug_assert!`/`panic!`（按致命 vs 可恢复逐点决定），`zmq_abort`→`std::process::abort()`。

### ADR-6：范围与特性门控
- **v1 必做**：transport `tcp`/`ipc`/`inproc`/`udp`(radio/dish/dgram)；security `null`/`plain`/`curve`/ZAP；全部 socket 类型（draft 类型走 `draft` feature）；公共 C API + `zmq_poll`/`zmq_poller`/`zmq_timers`/`zmq_proxy[_steerable]`。
- **特性门控**：`ws`/`wss`（WebSocket/TLS，用 `sha1`+`base64`+`rustls`）、`gssapi`（Linux + Kerberos）、`curve`（默认开）、`draft`。
- **不做（Windows 目标，明示为范围裁剪）**：PGM/NORM 多播（上游默认关、重 FFI、几乎全部 `unsafe` 来源）、TIPC（Linux 内核模块）、VMCI（VMware SDK）、VSOCK（Linux AF_VSOCK）。这些对应的测试在 Windows 矩阵中排除（见 §9）。

---

## 4. 目标工程结构（Cargo workspace）

```
libzmq_rust/
├─ Cargo.toml                 # [workspace] + [workspace.dependencies] 统一锁版本
├─ rust-toolchain.toml        # 固定 toolchain（stable + 可选 nightly 仅供 fuzz/miri）
├─ deny.toml  cbindgen.toml
├─ crates/
│  ├─ zmq-core/               # #![forbid(unsafe_code)]  —— 业务主体（LOC 大头，0% unsafe）
│  │   ctx / object / own / mailbox(命令) / reaper
│  │   poller(trait) / reactor / timers / signaler 前端
│  │   pipe(FSM) / fq / lb / dist / 订阅树(trie/mtrie/radix)
│  │   socket_base + 21 socket 类型 / options
│  │   session / engine(sans-io) / zmtp 握手 / 编解码 v1/v2/v3.1/raw
│  │   transport: tcp/ipc/inproc/udp(+地址解析) / (feature) ws/wss
│  │   security: mechanism trait + null/plain/curve + zap / z85
│  ├─ zmq-msg/                # unsafe 允许 —— msg_t union + VSM + 外部 free 回调
│  ├─ zmq-sys/                # unsafe 允许 —— 残余 syscall（setsockopt 长尾、sendmsg/recvmsg iovec、Win HANDLE）
│  ├─ zmq-pipe/               # unsafe 允许（可并入 zmq-msg）—— ypipe/yqueue 无锁 SPSC（loom 验证）
│  ├─ zmq-capi/               # unsafe 允许 —— C ABI：#[no_mangle] extern "C" zmq_*；crate-type=["cdylib","staticlib"]
│  └─ libzmq_rust/            # [[bin]] name="libzmq_rust" —— 诊断/echo/proxy 演示 + 冒烟入口
├─ tests/                     # 黑盒集成测试（按 C++ 一文件一二进制对应）
├─ benches/                   # criterion 微基准（inproc/radix 等）
├─ perf/                      # 移植 7 个 perf 驱动为 bin（CLI/输出与 C++ 完全一致，便于对拍）
├─ fuzz/                      # cargo-fuzz：每个 *_fuzzer.cpp → 一个 fuzz_target
└─ xtask/                     # gen-header / run-c-compat-tests / perf-compare 等自动化
```

**`unsafe` 量化的关键**：只有 `zmq-msg`/`zmq-sys`/`zmq-pipe`/`zmq-capi` 四个**小** crate 允许 `unsafe`，分子 = 这四个 crate 的 `unsafe` 行；`zmq-core` 编译期 `#![forbid(unsafe_code)]` 保证主体 0%。

`[profile.release]`：`lto="fat"`、`codegen-units=1`、`opt-level=3`、`panic="abort"`（C ABI 边界另用 `catch_unwind` 包裹，见 §7）。

---

## 5. 依赖选型（crate 映射表）

| 需求 | 选用 | 说明 / 否决项 |
|---|---|---|
| Reactor/poller | **`mio`**（备选 `polling`） | 一线程一 `Poll`；Windows IOCP/wepoll 免费。详见 ADR-2。 |
| 原始 socket 选项 | **`socket2`**（features=`["all"]`） | `set_nodelay`/`reuse_address`/keepalive/`IPV6_V6ONLY`/`set_nonblocking`；CLOEXEC/非继承默认正确。 |
| 平台 FFI | **`windows-sys`**（Win）/ **`libc`**（Unix） | 仅覆盖 socket2/mio 之外的长尾；优先安全封装。 |
| 无锁/并发 | **`crossbeam-channel`**（mailbox）/ `crossbeam-utils`（`CachePadded`/`Backoff`） | pipe 自移植，不用 crossbeam MPMC（epoch GC 不匹配 SPSC）。 |
| 共享缓冲/引用计数 | **`bytes`** + `std::sync::Arc` | 取代 `content_t`+`atomic_counter_t`；`BytesMut::split_to().freeze()` 实现零拷贝解码 arena。 |
| CURVE 加密 | **`crypto_box`**（feature `salsa20`→`SalsaBox`）+ `curve25519-dalek` | 正是 CurveZMQ 的 crypto_box（X25519+XSalsa20-Poly1305），Cure53 审计。否决 `dryoc`(未审计)/`sodiumoxide`(弃维护+C 依赖)/`xsalsa20poly1305`(已弃)。 |
| 对称 secretbox（cookie） | `crypto_secretbox` | CURVE server cookie。 |
| 常量时间比较 / 密钥擦除 | `subtle` / `zeroize`(+`secrecy`，可选 `memsec` 做 mlock) | 取代 `memcmp` / `secure_allocator_t`。 |
| Z85 | **自实现（~40 行，零 unsafe）** | `z85` crate 3.x 加 padding，破坏 RFC32 字节级一致；自写保证与 `zmq_z85_*` 互通。 |
| SHA1（WS 握手） | `sha1`（RustCrypto） | 协议强制，非安全选择。 |
| TLS（wss） | **`rustls`**（先 `ring` 后端，`aws-lc-rs` 作 feature）+ `rustls-pemfile` | 取代 GnuTLS，零 FFI；注意仅 TLS1.2+、证书校验更严（需自定义 verifier 复刻 `wss_trust_*`）。 |
| 大端序 | `u*::{to,from}_be_bytes`（或 `byteorder`） | 取代 `wire.hpp`。 |
| 内联小缓冲 | `smallvec` / `arrayvec` | `fast_vector_t`、VSM group 短名等。 |
| 错误/日志 | `thiserror` / `tracing`(编译期级别过滤，release 零开销) | 不在库内用 `anyhow`（会擦除 errno 映射类型）。 |
| 时间 | `std::time::Instant`（可选 `core::arch::_rdtsc` 快路径） | 取代 `clock.cpp` 的 `#ifdef` 丛林。 |
| 头文件生成 | `cbindgen`（build-dep） | 从 `zmq-capi` 生成与上游一致的 `zmq.h`。 |
| 测量/CI（不链接） | `tokei`/`ripgrep`/`cargo-geiger`/`cargo-audit`/`cargo-deny`/`criterion`/`cargo-fuzz`/`loom`/`miri`/`critcmp` | 见 §7、§8、§11。 |

---

## 6. 子系统迁移分解

> 难度沿用勘察评级；每个子系统给出**核心策略**与**`unsafe` 热点处置**。依赖关系决定 §10 的实施顺序。

### 6.1 core-actor-threading（难度：very-high）
`ctx / object / own / io_thread / reaper / mailbox / signaler / io_object / thread / command / ypipe / atomic_*`
- **策略**：识别「这本就是 actor 系统」，逐件映射到标准设施：
  - `command_t`（type enum+union+dest 指针）→ `enum Command { Stop, Own(OwnRef), Attach(EngineRef), Bind(PipeRef), ActivateWrite{msgs_read:u64}, ... }`，目标由「发往哪个 channel」表达而非消息内裸指针；21 路 `switch` → `match`。
  - `ctx._slots[tid]` 路由 → `Vec<Sender<Command>>`（或句柄自带 `Sender`）；`_empty_slots` 自由表 → `slab` + `SocketId`，保留 term=0/reaper=1 固定索引。
  - `own_t` 监督树 + seqnum 终止协议 → 忠实保留消息传递监督树；`delete this` → 「actor task 循环返回即 drop 自身状态」；保留显式 `term_acks` 计数复刻「等 N 个子确认」时序，`sent==processed` 半边由 channel 关闭语义替代。
  - `signaler_t`（eventfd/socketpair/Win loopback）→ 仅在命令通道需并入网络 poller 时保留 → `mio::Waker`；否则 channel 阻塞 recv 即够。
  - `mutex_t` 是**递归锁**：逐点审计 re-entrant lock（命令处理回调回锁、`mailbox_safe` 共享 socket `_sync`），Rust `Mutex` 非重入，需重构（重大隐患）。
  - 原子全部 → `std::sync::atomic` + 显式 `Ordering`，删除 8 路 per-arch 后端。
- **`unsafe` 热点**：signaler fd → `mio::Waker`（归零）；command union → enum（净安全收益）；ypipe → 见 6.9；裸 `object_t*` 跨线程 → channel `Sender`/`Arc` 句柄或 `slab` 代际索引（杜绝 UAF）。
- **风险**：终止协议死锁/泄漏、递归锁、唤醒合并语义（lost-wakeup vs per-msg 信号）、I/O 线程负载均衡 `choose_io_thread` 与 `ZMQ_THREAD_AFFINITY/PRIORITY` 可观测语义。需 `loom`/属性测试重点覆盖。

### 6.2 socket-base-and-types（难度：very-high，最大子系统）
`socket_base(2218) / pipe / fq / lb / dist / 21 个类型 / array`
- **策略**：**组合取代继承**。`SocketBase` 具体结构体持 `Box<dyn SocketType>`（21 个 pattern 实现）+ 共享态（pipe slab、端点 map、mailbox、options）。C++ 的「子类调父类具体 x 方法」复用（req→dealer、rep→router、pub→xpub、peer→server、router/stream→routing_base）改为**内嵌父结构体 + 委派**，不是 trait 继承。
  - `array_t<T,ID>` 自索引侵入数组 → `Vec<PipeId>` + `swap_remove`；`PipeId` 为代际索引（索引在容器而非元素内）。
  - 所有 `pipe_t*` → 经中央 `Slab<Pipe>` 解析的 `PipeId`，一举消除别名裸指针与 self-delete；`fq/lb/dist` 的 swap-分区算法**逐字保留**（性能心脏），只把 `_array_index` 去掉。
  - `dist_t` 手写 `add_refs/rm_refs` → `Arc<Content>::clone`（热点变安全代码）。
  - 线程安全 socket（server/client/radio/dish/...）→ `Mutex<SocketBase>` 包装或两套 wrapper 类型（`ThreadSafe<S>`=Mutex / 普通=无锁）。
- **`unsafe` 热点**：msg union（见 6.3）；`dist` 引用计数→`Arc`；ROUTER/STREAM 的 `blob_t reference_tag_t` 借用 + `const_cast` → `&[u8]` 借用键（`BTreeMap::get` 接受 `Borrow`，零拷贝零 unsafe）；`i_mailbox` downcast → `enum Mailbox{Fast,Safe}` + `match`。
- **风险**：pipe 终止 6 状态 FSM（逐态移植+fuzz）、多帧原子性（`_more`/`_dropping`/`-2` 返回/中途死管道回滚）、RR 公平性顺序、深委派链漏步（如 rep 复制路由信封、req 清陈旧回复）。

### 6.3 message-and-codec（难度：high）
`msg / metadata / blob / encoder/decoder(CRTP) / v1/v2/v3.1/raw / decoder_allocators / wire`
- **策略**：见 ADR-3。`msg_t` union 保留于 `zmq-msg`；三处引用计数（content/long_group/metadata/arena）全部坍缩到 `Arc`；CRTP + 成员函数指针状态机 → 显式 `enum State` + 一个泛型填充循环，对外 `trait Encoder`/`trait Decoder`（每连接选一次，动态分发可接受）。零拷贝 arena → `BytesMut::split_to().freeze()`。编解码 v1/v2/v3.1/raw 各 ~70–140 行字节摆弄，近机械移植（`to_be_bytes`）。
- **`unsafe` 热点**：C ABI 的 64 字节 `zmq_msg_t` 与 `msg_free_fn`（隔离在 `zmq-capi`+`zmq-msg` 单一 `Drop`）；arena 别名 → `Arc<Arena>`+slice（安全）；VSM 内联 → `[u8;33]`+len（安全）；成员函数指针 → enum（净安全收益，最大避险点）。
- **风险**：64 字节 ABI 一致（需 `const` size 断言）；零拷贝吞吐（一次接收一次分配，批内共享）；`max_vsm_size=33` 与指针宽度相关；引用计数 `shared` 标志语义（C++ 非共享 LMSG 的 refcnt 首拷贝前未初始化，`add_refs` 置 N+1）→ N 次 `Arc::clone` 须仔细映射；`Identity`→`Routing-Id` 别名保留；外部 free 回调的线程/一次性语义。

### 6.4 engine-session-zmtp（难度：very-high）
`session_base / stream_engine_base / zmtp_engine / raw_engine / stream_{connecter,listener}_base`
- **策略**：写成 **sans-io 状态机**（ADR-1 的洞见落地）：协议阶段 → `enum EngineState{ Greeting, RoutingId, MechanismHandshake, Streaming }` + `match`；`_next_msg`/`_process_msg` 成员指针消失。ZMTP greeting 字节逻辑（第 9 字节 bit0、首字节 0xff、12→64 增长、20 字节机制 `memcmp`）即一致性规范，**逐字节复刻**并独立单测。`delete this` 自毁 → pump 返回 `ControlFlow::Break(ErrorReason)`，所有者在返回后 drop（消除 UAF 隐患）。`engine_error` 的 connection/timeout/protocol 归因驱动「重连 vs 终止」与 `ZMQ_RECONNECT_STOP_*`，须精确。
- **`unsafe` 热点**：fd 字节 I/O → `socket2::Socket`/`mio` 的 `Read/Write`（热路径 0 unsafe）；零拷贝 arena → `bytes`；msg union → enum（见 6.3）；wire 读写 → `from_be_bytes` + 切片比较。
- **风险**：背压/HWM（`_input_stopped`/speculative write/`out_batch_size` 批量）latency 复刻；自连接边界；终止顺序（linger 计时器、`_terminating_pipes`、flush-then-terminate）；ZMTP 版本互通（v1.0 幽灵订阅注入、v3.0 `downgrade_sub`、ZAP 拒绝 v1/v2）；心跳 PING/PONG（≤16B context echo、ttl×100、入流量取消计时器）。**保持「一连接=一 task=独占状态」以维持单线程无锁假设。**

### 6.5 transport-tcp-ipc-inproc（难度：high）
`tcp / tcp_address / tcp_{connecter,listener} / ipc_* / ip / ip_resolver / address / endpoint / socks*`
- **策略**：三招——
  1. 两处手写 union 坍缩：`address_t::resolved` → `enum ResolvedAddress{Tcp,Ipc,Udp,Inproc,...}`；`ip_addr_t` → `std::net::SocketAddr`，仅在 syscall 边界经 `socket2::SockAddr` 转 OS sockaddr。
  2. 以 `socket2::Socket` 为脊柱（socket/CLOEXEC/非阻塞/accept/connect/bind/listen/常用 setsockopt），仅长尾选项落 `sockopt.rs` 薄 FFI。
  3. async-connect 模式（open→connect EINPROGRESS→POLLOUT→SO_ERROR→engine|reconnect）在 tcp/ipc/socks 字节级一致，提取为一个 `StreamConnecterBase` + `Transport` 钩子（enum 分发）。
  - inproc **不是 socket transport**：全在 ctx 端点 map + pipe 配对；本子系统只贡献协议常量与地址校验。
  - `OwnedFd`/`Option<OwnedFd>` 使 `retired_fd` 哨兵与双重 close 不可表达。
- **`unsafe` 热点**：长尾 setsockopt（一个泛型 `set_sockopt<T:Copy>` 单 unsafe）；`getaddrinfo`（RAII 守卫，数值路径走 `std::net` 无 unsafe）；NIC 名解析（`if-addrs` crate）；sockaddr↔SocketAddr（`socket2::SockAddr`）；AF_UNIX 抽象 socket（单 helper）；**Windows `make_fdpair` 仿真**（命名互斥/事件 + 1MB 慢启动绕过，最大 unsafe 集中处，平台门控）；SO_PEERCRED（Linux 用 `UnixStream::peer_cred` 零 unsafe）。
- **风险**：errno/WSA 精确映射（重连分支依赖 `ECONNREFUSED` 等）、EINPROGRESS 平台差异、AF_UNIX 抽象 socket 与 unlink/rmdir 通配清理、`make_fdpair` 仿真死锁/延迟、TCP 热读写零分配、IPv6 zone_id/`AI_V4MAPPED`、accept-filter CIDR 与 IPC peercred 过滤（安全相关）。

### 6.6 transport-udp-ws-multicast（难度：high）
`udp_engine / udp_address`（必做）｜`ws_*/wss_*`（feature `ws`/`wss`）｜`pgm_*/norm_*`（**不做**）
- **策略（三同心环，按序）**：
  - **Ring 1（必做）UDP** radio/dish/dgram：无握手、自包含，`socket2`+`std::net::UdpSocket`；group 前缀帧（1 字节 group 长 + group + body）平凡、无 unsafe。
  - **Ring 2（feature）WS/WSS**：是 TCP 流引擎之上的协议层，须 TCP/`stream_engine` 先落地。**组合**：泛型 `StreamEngine<P: Protocol>`，WS 供帧+握手、WSS 用 rustls 包字节流并覆写 read/write。两个逐字符握手 enum + `_next/_process` 指针 → 显式 `State` enum+match。GnuTLS→rustls、SHA1/base64→crate。掩码 XOR → 切片 zip。
  - **Ring 3（不做）PGM/NORM**：包外部 C 库、无 Rust 等价、几乎全部 unsafe（FFI、不透明句柄裸指针往返、侵入裸指针链表、Windows 桥接线程、struct-as-bytes transmute）。为达 <10% unsafe，**v1 排除**（与上游默认关一致）。
- **`unsafe` 热点**：UDP 多播 setsockopt（`socket2` 覆盖绝大多数，残余单一 `set_opt<T>`）；WSS rustls 非阻塞 I/O 用 `std::io::Read+Write over socket2`（0 unsafe）；零拷贝 → `bytes`。
- **风险**：WS 握手怪癖（仅 ZWS2.0 子协议、头大小写/空白、`Connection` 多值）字节级一致性；掩码/零拷贝 +1/+2 偏移；rustls vs GnuTLS 语义差（TLS1.2+、证书校验更严、`wss_trust_*`）；UDP 8192 缓冲截断、group ≤255、raw 模式 IPv4-only。

### 6.7 poller-io-multiplexing（难度：high）
`poller(选择器) / poller_base / epoll/select/poll/kqueue/devpoll/pollset / socket_poller / polling_util / timers / wepoll`
- **策略**：识别**两个独立 poller**，分别处理：
  - **内部 I/O 线程 poller**：~3700 LOC per-OS → `mio::Poll` + `slab::Slab<FdEntry>`（key=`Token`）。`poll_entry_t*` 塞 userdata、retired-fd per-callback 重校验两大难点消失（slab 代际 key + 循环外集中删除）。单 worker 线程无锁假设 → 用所有权编码（slab+Poll 归 worker 线程，注册经命令 channel + `mio::Waker` 唤醒）。保留 `EPOLLERR/HUP→in, then OUT, then IN` 派发顺序。
  - **公共 `socket_poller_t`/`timers_t`**：电平触发的 API 层 poller，通过 socket 的 `ZMQ_FD` 通知 fd + 重读 `ZMQ_EVENTS`——这是 **ZMQ 语义不是 OS 细节**，须**原样保留**（即使底层换 mio），只换 fd-set 管道。两个计时器设施都是按到期 multimap（非时间轮）→ `BTreeMap<u64,Vec<Timer>>`+`HashSet<id>` 惰性取消，可顺手把 cancel 优化到 O(log n)。
- **`unsafe` 热点**：wepoll FFI/`epoll_data_t` union → mio 内部（归零）；fd↔内核注册 → mio；C ABI `zmq_poller_*`/`zmq_timers_*`（void* + `void(*)(int,void*)` 回调）→ 仅 `zmq-capi` 薄层；`atomic_counter` → `std::sync::atomic`（0 unsafe）。
- **风险**：边沿 vs 电平不匹配（`ZMQ_FD` 边沿 + `ZMQ_EVENTS` 重检循环须精确，否则挂起或忙转）；worker 无锁假设；Token 复用 vs 指针稳定（须代际 key）；Windows 性能（AFD/IOCP vs 手调 select 家族分区）；计时器宽容惰性取消语义（#3645）；devpoll/pollset/AIX/Solaris 放弃（明示降级，回退 poll）。

### 6.8 security-crypto-zap（难度：high）
`mechanism(_base) / null / plain_{client,server} / curve_{client,server,...} / gssapi_* / zap_client / secure_allocator / random / z85`
- **策略**：消除虚/菱形继承（`mechanism_t`←虚继承→`zap_client`+`curve/gssapi_base`→`curve_server`）→ **组合 + 闭合 `enum Mechanism` + `match`**：ZAP 作 `ZapClient` 字段、CURVE 记录层作 `CurveEncoding` 字段。每机制 = 小状态机 `step(&mut self,&mut Session,msg)->Result`。CURVE 走 libsodium「easy」路径，丢弃 ZEROBYTES/BOXZEROBYTES 填充；`crypto_box` 的 `SalsaBox` encrypt/decrypt + beforenm 预计算 1:1 对应 produce/process，**线序字节一致**。保留全部 nonce 前缀（`"CurveZMQHELLO---"`/`"WELCOME-"`/`"COOKIE--"`/`"VOUCH---"`/`"CurveZMQINITIATE"`/`"CurveZMQREADY---"`/`"CurveZMQMESSAGES/C"`）与严格单调 nonce 重放检查。密钥/明文用 `Zeroizing`/`Secret`，cookie/key 比较用 `subtle::ConstantTimeEq`（比 C 的 `memcmp` 更优且不改行为）。手写命令解析（指针+剩余字节算术）→ `&[u8]` 切片 + `.get(range)`（边界安全，大量 LOC 转安全）。RNG 分裂：CURVE 用 `OsRng`，非安全路由 id 用 `SmallRng`（勿混用）。
- **`unsafe` 热点**：GSSAPI FFI（唯一真 unsafe，特性门控、默认关、不计入典型构建预算）；RNG/`getrandom`（crate 内部封装，子系统 0 unsafe）；可选 mlock（默认 `zeroize` 无 unsafe）；C ABI `zmq_curve_keypair`/`zmq_z85_*`（仅薄 shim）。
- **风险**：CURVE 线序偏移字节级（HELLO 200B、WELCOME 168B、INITIATE≥257、hello+80/+112/+120）；原语必须正好 Curve25519+XSalsa20+Poly1305（勿用通用 AEAD）；nonce 严格递增 + 初值=1；ZAP 8 帧请求/7 帧回复 + 「立即读回复」怪癖 + EAGAIN→返回 1 路径；密钥擦除 mlock 平衡；安全 vs 非安全 RNG 不可混。

### 6.9 datastructures-utils（难度：high）
`ypipe/yqueue/ypipe_conflate/dbuffer/atomic_* / trie/mtrie/radix_tree/generic_mtrie / array/dist / clock/err/random/config`
- **策略**：分两块——
  - **数据结构工具**（trie/mtrie/radix_tree/array/dist/clock/err/random/config）**几乎全可安全移植**：C union→Rust enum（`Children{None,One,Many{table:Vec<Option<Box<Node>>>}}`）；radix_tree 的 malloc 字节 blob+memcpy 偏移访问 → 类型化 `Node{refcount:u32,prefix:Vec<u8>,edges:Vec<(u8,Box<Node>)>}`（**消除本子系统最密集 unsafe 的单一决策**）；裸指针订阅集 → `HashSet<PipeId>`；`void*`+fn-ptr 回调 → 闭包；per-arch 原子/时钟 `#ifdef` → `std::sync::atomic`/`Instant`。**保留两个非显然不变量**：`mtrie::rm` 显式栈遍历（防远端可控订阅深度爆栈，安全相关）；`atomic_counter` 指针对齐（SPARC）。
  - **`ypipe`/`yqueue` 无锁 SPSC** = 唯一真硬核，见 ADR-4，关进 `zmq-pipe` 单模块，`loom`+`Miri`/TSan 验证。
- **`unsafe` 热点**：ypipe 的 `AtomicPtr` 会合点 + 跨线程读对方平凡字段 + `Send/Sync` 手动实现（必要 unsafe，~150–200 LOC，隔离）；radix blob→类型结构（归零）；trie union→enum（归零）；rdtsc 内联汇编→`Instant`（或 1 行 `core::arch::_rdtsc` cfg）；err backtrace→`backtrace` crate。
- **风险**：内存序一致（弱内存 ARM/POWER 上削弱即偶发腐败，须 loom/TSan）；radix 类型化后分配/间接增多可能拖慢 XPUB 匹配吞吐（须基准，必要时 arena/`SmallVec`）；丢失 yqueue 单备用块稳态零分配；false sharing（`CachePadded`）；表压缩/split-merge 索引不变量；爆栈回归；abort 语义漂移（unwind 跨无锁代码会留下撕裂状态）。

### 6.10 public-c-api-options（难度：high）
`zmq.cpp(1827) / options.cpp(1422) / zmq_utils / proxy(555) / zmq.h / zmq_draft.h`
- **策略**：两薄层覆盖安全核心——
  - **Layer 1 `zmq-capi`**：`#[no_mangle] extern "C"`，只做 void* 句柄校验（null + magic-tag，复刻 `check_tag`）、经 ~3 个泛型 pod helper 读写 C 缓冲、`Result→ -1/0/NULL + errno`、转发 Layer 2。
  - **Layer 2 `Options` 结构体 + setsockopt/getsockopt**：整数 `match` on 原始 option id（**不**在 FFI 边界强制 enum——未知 id 须返回 EINVAL，option 探测是真实用例）。`Default` 复刻构造器字面默认值（hwm=1000、rate=100、recovery_ivl=10000…）；逐臂复刻校验规则（`is_int` 长度、范围、strict/relaxed bool/string、`HEARTBEAT_TTL` ms↔分秒、CURVE raw/Z85 尺寸）。
  - **关键边界**：`options_t` 只存**值**（~80 个 option）；**行为型 option**（SUBSCRIBE/ROUTER_MANDATORY/XPUB_*/PROBE_ROUTER/REQ_*/STREAM_NOTIFY）与**只读状态 option**（FD/EVENTS/RCVMORE/LAST_ENDPOINT/TYPE/THREAD_SAFE）由 socket_base/各类型分发——本层须暴露 trait seam 给它们。
  - proxy 7-poller 背压状态机 + 控制协议（PAUSE/RESUME/TERMINATE/STATISTICS 的 8×u64 交叉积统计）按状态机移植，复用 §6.7 poller 抽象。Z85 表与 proxy 统计字节级移植。draft（类型 12–20、option 93–124）整体 `draft` feature 门控。
- **`unsafe` 热点**：每个 `zmq_*` 从 void* 还原 T（漏斗到 1–2 个 `as_socket`/`as_ctx` helper）；`do_set/getsockopt` 类型化读（3 个泛型 `read_pod<T>`/`write_pod<T>`/`read_bytes`）；`zmq_msg_t`↔`msg_t`（`#[repr(C)]` + const size 断言）；`linger` 跨线程 `AtomicI32`（反而比 C++ 减 unsafe）；errno 传播（单一 `set_errno`）；libsodium FFI（用纯 Rust X25519 则 0 unsafe）；`zmq_poll/ppoll` 构建 pollfd/fd_set（委派 poller 抽象）。
- **风险**：ABI 漂移（`zmq_msg_t` 大小/对齐、枚举判别值、option id 须 const 断言对齐 `zmq.h`）；校验行为一致（一堆不一致 legacy 规则，决定 EINVAL/EFAULT 表面）；FFI 边界过度用 enum 会拒绝上游容忍的未知 id；proxy 语义/统计格式一致；linger 原子序；errno 保真（ENOTSOCK/EFAULT/EINVAL/ENOTSUP）；**本层 FFI/指针密集，不严格漏斗就会单独撑爆 unsafe 预算**。

---

## 7. `unsafe` < 10% 策略与测量

### 7.1 「薄 unsafe 核心 + 安全外壳」
- **不可避免、保留**（4 处，均封在安全模块 API 后）：
  1. C ABI 导出层（`zmq-capi`）：~150 个 `extern "C"` × ~5 行 ≈ 600–900 行（最大块，浅而统一）。
  2. `msg_t` VSM union（`zmq-msg`）：~120–200 行；tag 不变量手工保证，统一经 `kind()` 访问 + Miri。
  3. 残余 syscall（`zmq-sys`）：`sendmsg/recvmsg` iovec、长尾 setsockopt、Win HANDLE ≈ 80–150 行。
  4. 外部零拷贝 free 回调（`zmq-msg` 的 `ExternC` Drop 臂）：~10–20 行。
- **可消除、用 crate → 首方 0 unsafe**：无锁 pipe/CAS→`crossbeam`/自移植隔离；poller→`mio`；socket 选项 syscall（90%）→`socket2`/`mio`；引用计数共享内容→`Arc`/`bytes`；堆缓冲→`Box<[u8]>`/`Vec`/`Bytes`。
- **预算估算**：首方 unsafe ≈ 850–1330 行，对 25–40K LOC 核心 ≈ **2.5–5%**（悲观端 5.3%），到 10% 有充足余量。

### 7.2 测量与门禁（三管齐下）
1. **首方行比（硬约束）**：`tokei` 取各 crate 非测试非注释 LOC 作分母；脚本 brace-match 每个 `unsafe {`/`unsafe fn` 体求和作分子；CI 脚本 ratio > 0.10 即失败（内部目标 0.06）。
2. **静态强制（防漂移）**：`zmq-core` 及所有应纯安全的 crate 加 `#![forbid(unsafe_code)]`——`unsafe` 只能在 `zmq-msg`/`zmq-sys`/`zmq-pipe`/`zmq-capi` 累积，`tokei` 这四个 crate 即得分子。
3. **供应链可见性（非约束）**：`cargo geiger --forbid-only`（informational）、`cargo audit`、`cargo deny`（许可，libzmq 为 MPL-2.0）。继承的 crate unsafe（mio/socket2/...）**不计入**首方分子，单独报告。
- **纪律**：每个 `unsafe` 块上方必须有 `// SAFETY:` 注释（CI grep 强制）；`zmq-msg`/`zmq-sys`/`zmq-pipe` 过 `cargo miri test`；ypipe 过 `loom`。

---

## 8. 性能 ≥ 95% 策略与测量

### 8.1 保 95% 的杠杆
- **`msg_t`/VSM**：受控 union 保小消息内联零分配（每 send/recv 都触及，决定性）。
- **pipe**：自移植 ypipe 维持单 CAS/批 + 稳态零分配 + cache 行分离（`CachePadded`）。
- **引用计数**：`Arc`/`Bytes` 与 `atomic_counter_t` 同质。
- **socket/poller**：`socket2`/`mio` 薄封装，编译期抽象、运行期无开销；保留 speculative read/write、`out_batch_size` 批量、TSC 节流的命令检查。
- **零拷贝多帧**：`sendmsg/recvmsg` iovec scatter-gather（`zmq-sys`，unsafe）。
- **构建**：release `lto="fat"` + `codegen-units=1` + `target-cpu=native`；`#[inline]` msg 访问器与 capi shim，使 FFI→core 边界无额外调用开销。

### 8.2 对拍与门禁
- **移植 7 个 perf 驱动**为 bin（`perf/{local,remote,inproc}_{lat,thr}`、`proxy_thr`），**CLI 参数与输出格式（msg/s、Mb/s、latency µs）与 C++ 完全一致**，使现有 C++ 二进制与 Rust 二进制可头对头跑。
- **criterion 微基准**：inproc thr/lat、`radix_tree`（对应 `perf/benchmark_radix_tree` + `unittest_radix_tree`）；lat 用 REQ/REP（local+remote_lat），thr 用 PUSH/PULL（local+remote_thr），含可选 CURVE 吞吐。
- **门禁**：把 C++ 基线（pinned commit）数值 checkin 为 JSON；`xtask perf-compare` 计算 Rust/C++ 比值，任一 (size,count) 点 < 0.95 即 **CI 失败**；`critcmp`/`cargo-criterion` 做 PR 间回归对比。固定 runner + CPU 亲和降方差。

---

## 9. 测试迁移策略（把 `tests/` 全部转 Rust）

### 9.1 总体方针
- **主要面向 Rust 安全 API 写测试**（这是 Rust 重写，测试即 Rust API 的规范）；**同时**保留 C ABI 兼容层，让**一小撮代表性用例经 C ABI 跑**，并可用 `xtask` 把**上游原始 C 测试**直接链接 Rust `.dll/.lib` 对拍——这是「全部通过 + 行为一致」最强信号。
- **分层**：7 个白盒 `unittests/`（需私有类型 ypipe/mtrie/radix/poller/ip_resolver/curve_encoding）→ crate 内 `#[cfg(test)]` 模块；130 个行为测试 → `tests/*.rs` 黑盒集成（一文件一二进制，隔离 ctx_term 崩溃）。
- **先建共享 harness crate `zmq-testutil`**（是 ~7 个测试的前置）：`bounce`/`expect_bounce_fail`（多帧 REQ/REP echo + RCVMORE 校验）、`s_send_seq`/`s_recv_seq`、`test_context_socket` 生命周期（RAII guard，Drop=teardown + 泄漏检查，复刻 MAX_TEST_SOCKETS）、`bind_loopback_ipv4/ipv6`+`test_bind`（LAST_ENDPOINT 通配解析）、`connect_socket`/`bind_socket_resolve_port`（裸 BSD socket 对端，供 STREAM/mock）、`is_ipv6_available`/`is_tipc_available` 运行时探测、mock ZMTP greeting 字节数组（`zmtp_greeting_null/curve`、`zmtp_ready_dealer/xpub/sub`）、`testutil_monitoring`（`get_monitor_event[_v2]`/`expect_monitor_event[_multiple]` + v1/v2 双格式 + 对已知 flaky `HANDSHAKE_FAILED_NO_DETAIL`/EPIPE 的容忍）、`testutil_security`（`setup_context_and_server_side` + ZAP 认证线程 `zap_handler_generic` 的 ~10 种 `zap_protocol_t` 故障注入 + curve 密钥）。
- **Unity→Rust 机械映射**：`setUp/tearDown`→RAII `TestContext` guard；`TEST_ASSERT_SUCCESS_ERRNO`/`FAILURE_ERRNO`→`expect_errno(EAGAIN,...)` helper；`RUN_TEST`→cargo harness。固定端口用例（ENDPOINT_0..5=tcp 5555-5558/udp 5559-5560、PORT_6=5561）用 `serial_test` 串行化避免并行抢端口。`SETTLE_TIME` 统一为 `const SETTLE_TIME: Duration = 300ms`（支持 `ZMQ_TEST_SETTLE_TIME` 环境覆盖）；`setup_test_environment` 的 POSIX `alarm()` 看门狗→每测试超时（`ntest::timeout` 或看门狗线程）。
- **Fuzzer**：每个 `*_fuzzer.cpp`→一个 `fuzz/fuzz_targets/*.rs`（`fuzz_target!`），复用现有 seed corpus；**另**加廉价 `#[test]` 回放 seed corpus（C 测试本就用 `fuzzer_corpus_encode` 这么做），使其在 Windows `cargo test` 也跑；真正的 coverage-guided fuzzing 放 Linux CI（libFuzzer+ASan 在 MSVC 困难）。

### 9.2 测试分类与策略（共 142 test + 12 fuzzer + 7 unittest + 8 perf）

| 类别 | 数量 | 难度 | Rust 策略要点 |
|---|---:|---|---|
| reqrep / dealer-router / spec | 18 | 中 | 套件核心；`spec_*` 是 ZMTP/RFC 顺序+公平队列最强行为 oracle，**优先移植**。inproc/tcp 变体 Windows OK。 |
| pubsub / xpub / xsub | 14 | 中 | 订阅转发 + topic 匹配（radix/mtrie）是承重逻辑；`test_mock_pub_sub` 用裸 BSD socket 手工 ZMTP greeting，谨慎移植 mock helper。重度依赖 SETTLE_TIME。 |
| transport: tcp/inproc/pair/bind-connect | 22 | 中 | bind/connect 生命周期、LAST_ENDPOINT 通配、重连计时器、HWM；`test_use_fd/srcfd` 传入预开 BSD fd（Windows 用 WSASocket）。stress 类放宽超时。Windows OK。 |
| stream / raw / socket-type 行为 | 11 | 中 | ZMQ_STREAM 裸 TCP + 路由 id 帧；SCATTER/GATHER、CLIENT/SERVER、RADIO/DISH、CHANNEL 走 `draft` feature。 |
| message api / msg-flags / iov / metadata | 11 | 低 | 多为单线程无网络，**最易入手**，验证 Rust `zmq_msg_t` 等价物（init/size/data/copy/move/close、SHARED、ffn、iov、`zmq_msg_gets`）。部分 draft 门控。 |
| ctx options / 生命周期 / capabilities | 7 | 低 | `zmq_ctx_set/get`、`ctx_term` 阻塞/shutdown、`zmq_has()`、`atomic_counter_*`、`THREAD_SAFE`。`test_capabilities` 须与 Rust 构建的 `zmq_has` 一致。 |
| security NULL/PLAIN/CURVE/GSSAPI/ZAP | 6 | 高 | 最难非 fuzzer 桶；依赖整个 `testutil_security`+`testutil_monitoring`（**先建**）。CURVE 走 `curve` feature（curve25519 后端）；GSSAPI=Linux-only/延后；ZAP 走 inproc，Windows OK。 |
| fuzzers (libFuzzer) | 12 | 中 | 1:1→cargo-fuzz；复用 seed corpus；加 corpus-replay `#[test]` 跑在 Windows。curve/ws fuzzer 特性门控。 |
| monitor / socket events | 1 | 中 | `zmq_socket_monitor` + 事件协议；需 `testutil_monitoring`（v1+v2 双格式）。inproc，Windows OK。 |
| proxy / device / steerable | 6 | 中 | 后台线程 + 控制 socket（PAUSE/RESUME/TERMINATE/STATISTICS）；tcp/inproc，Windows OK。 |
| poller / timers / zmq_poll / ppoll | 7 | 高 | `test_poller`/`test_timers` 走 `draft`；`zmq_poll_fd` 混合裸 fd+zmq socket；`ppoll_signals`(sigmask)+`busy_poll`=Linux-only `#[cfg(unix)]`；`heartbeats` 验 PING/PONG。验证 Rust poller 支持裸 Windows SOCKET。 |
| transport: ipc | 6 | 高 | `#[cfg(unix)]` 为主；Windows AF_UNIX 仿真覆盖 `pair/reqrep/wildcard/rebind` 部分子集（逐测试验证），`filter_ipc`(SO_PEERCRED)/`abstract_ipc`(Linux 抽象命名空间) Unix-only。 |
| transport: tipc | 9 | 低(机械) | **Windows 排除**（Linux 内核模块，`is_tipc_available` 运行时探测）；tcp/inproc 兄弟的机械克隆，需要时 `#[cfg(target_os="linux")]`。 |
| transport: vmci/vsock | 4 | 低 | **Windows 排除**（VMware SDK / Linux AF_VSOCK）。 |
| websocket ws/wss | 2 | 高 | `ws`/`wss` feature；ws 需帧+握手，wss 加 rustls；裸 socket 用 IPPROTO_WS/WSS(10000/10001) 标记。 |
| crypto/codec 原语 (z85/base85/sodium) | 3 | 低 | `test_base85` 纯函数 `#[test]`；`test_sodium`→换 Rust curve 后端 init。 |
| misc/regression/platform-edge | 8 | 中 | `test_fork`/`ppoll_signals`=Unix；`cap_net_admin`(CAP_NET_ADMIN+sudo)=Linux 排除；`socks`(需 SOCKS server)=延后；`peer/peer_disconnect`=draft；`issue_566`/`system`/`timeo` 逐个分诊。 |
| **白盒 unittests** | 7 | 高 | crate 内 `#[cfg(test)]`：`ip_resolver`/`udp_address`/`mtrie`/`radix_tree`/`curve_encoding`(curve)/`poller`/`ypipe`。 |

### 9.3 平台特性门控矩阵（Windows-11 目标基线）
- **Windows 直接排除**（复刻 `tests/CMakeLists.txt`）：全部 9 个 `*_tipc`、`*_vsock`(2)、`*_vmci`(2)、`abstract_ipc`、`filter_ipc`、`security_gssapi`、`socks`、CMake 标 `!WIN32` 的若干 null/fuzzer、`fork`、`zmq_ppoll_signals`、`pair_tcp_cap_net_admin`、`busy_poll`。
- **`#[cfg(unix)]` + 运行时 skip**：其余 ipc:// 子集（Windows AF_UNIX 仿真逐测试验证）。
- **`draft` feature**：poller/timers/client_server/radio_dish/scatter_gather/dgram/peer[_disconnect]/channel/hello|disconnect|hiccup_msg/msg_init/router_notify/xpub_manual_last_value/xsub_verbose/pubsub_topics_count/app_meta/zmq_ppoll_fd/thread_safe。
- **`curve` feature**：security_curve + curve fuzzers + sodium + `unittest_curve_encoding`。
- **`ws`/`wss` feature**：ws/wss transport + ws fuzzers。
- 用 Rust `cfg(target_os/target_family)` + cargo features 编码该矩阵，使 Windows `cargo test` 仅编译/运行受支持子集。

---

## 10. 分阶段实施计划（Milestones）

> 严格**自底向上**，每阶段产出可测产物。粒度标注：S(<1 周)、M(1–2 周)、L(3–4 周)、XL(>1 月)，单位为 1 名熟练 Rust+系统工程师；多人可并行已标注的独立项。整体属 **XL×多** 的大型工程。

| # | 里程碑 | 内容 | 量级 | 依赖 | 验收 |
|---|---|---|---|---|---|
| **M0** | 脚手架 | workspace、5 个 crate、CI（fmt/clippy/test/geiger/deny/unsafe-ratio 脚本/perf 框架）、`xtask`、`cbindgen` 生成 `zmq.h` 骨架、`libzmq_rust` bin 空壳 | S | — | CI 绿、空 `zmq_version` 经 C ABI 可调 |
| **M1** | 基础设施 | err/errno 映射、config 常量、wire(be bytes)、**Z85 自实现**、clock(Instant)、blob、原子→std；`zmq-testutil` 骨架 | M | M0 | z85/base85/atomics/ancillaries 单测过 |
| **M2** | 消息层 `zmq-msg` | msg union+VSM、`Arc`/`Bytes` content、metadata、group、外部 free 回调 + Drop；Miri 过 | M | M1 | msg_init/flags/ffn/iov/metadata 单测过 |
| **M3** | 无锁管道 `zmq-pipe` | 忠实移植 ypipe/yqueue（隔离 unsafe）+ conflate/dbuffer + 命令 `enum Command`；loom+Miri 过 | M | M1 | `unittest_ypipe` 等价测试过 |
| **M4** | Reactor | `Poller` trait + mio 后端、signaler(`mio::Waker`)、io_thread 循环、timers(BTreeMap)；`unittest_poller` 等价 | L | M3 | 裸 fd 读写事件派发顺序正确 |
| **M5** | Actor/Ctx | object/own 监督树 + mailbox(crossbeam) + reaper + ctx slot 注册 + **终止协议**；loom 覆盖 | L | M4 | `ctx_options`/`ctx_destroy`/`issue_566` 过 |
| **M6** | 管道+多路 | pipe_t 6 态 FSM + fq/lb/dist + 订阅树(trie/mtrie/radix，`unittest_mtrie/radix`) | L | M5 | inproc PAIR/PUSH-PULL 收发 + 订阅匹配单测过 |
| **M7** | 编解码+引擎 | v1/v2/v3.1/raw（sans-io，字节级单测）+ stream_engine(sans-io) + zmtp greeting FSM + raw_engine + session | L | M6,M2 | ZMTP 握手对拍上游、`heartbeats` 过 |
| **M8** | TCP/inproc | 地址解析(socket2/SockAddr) + tcp connecter/listener + inproc 配对 + reconnect | L | M7 | `reqrep_tcp/inproc`/`pair_tcp`/`spec_*`/`last_endpoint`/`reconnect_*` 过 |
| **M9** | Socket 类型 | socket_base + 11 稳定类型 + draft(feature) + routing_socket_base | L | M8 | pubsub/router/dealer/stream/(draft)client_server 等过 |
| **M10** | Options + 公共 API | options_t + set/getsockopt 全臂 + `zmq-capi` 全量 106 函数 + zmq_poll/ppoll + socket_poller/timers 公共 API + proxy | L | M9 | `setsockopt`/`proxy*`/`poller`/`timers`/`monitor` 过；C 兼容对拍子集 |
| **M11** | 安全 | mechanism enum + null/plain/curve + ZAP + secure 擦除；`unittest_curve_encoding` | L | M7,M10 | `security_null/plain/curve/zap`、CURVE 线序对拍上游 |
| **M12** | UDP | udp_engine/udp_address + radio/dish/dgram | M | M9 | `radio_dish`/`dgram` 过 |
| **M13** | 测试全量 | 按 §9 移植全部适用用例 + 平台门控矩阵 + fuzz 目标 + corpus replay | XL | M8–M12 | Windows 矩阵 `cargo test` 全绿 |
| **M14** | 性能调优 | 移植 perf 驱动、criterion、对拍门禁；按热点（msg 构造/析构、inproc 管道、TCP 读写）调优至 ≥95% | L | M13 | 所有基准 Rust/C++ ≥0.95 |
| **M15** | 可选 transport | `ws`/`wss`(feature)；（评估后决定是否）gssapi | L | M14 | `ws_transport`/(可选)`wss_transport` 过 |
| **M16** | 收尾 | 文档、`zmq.h` ABI 断言、`unsafe`/perf 最终核验、发布产物 | M | M15 | 全部验收标准达成 |

**关键路径**：M0→M1→M2/M3→M4→M5→M6→M7→M8→M9→M10→M11/M12→M13→M14。M2/M3、M11/M12、各 transport 与多数 socket 类型可并行。

---

## 11. 风险登记册（Top 风险与缓解）

| 风险 | 影响 | 缓解 |
|---|---|---|
| **终止协议**（own_t seqnum/term_ack + ctx_term 阻塞握手 + reaper done）移植失真 | `ctx_term` 挂起 / 双重释放 / 在途命令 UAF | 忠实复刻时序 + 显式 term_ack 计数 + loom/属性测试重点覆盖（M5） |
| **递归 mutex** 直译 | 命令处理回锁→死锁 | 审计每个 re-entrant 锁点并重构（M5/M2 早做） |
| **pipe 终止 6 态 FSM / 多帧原子性** | 关闭挂起、丢末帧、REQ/REP 信封静默损坏 | 逐态移植 + fuzz；保留 `_more/_dropping/-2` 语义（M6） |
| **ypipe 内存序**削弱 | 弱内存平台偶发管道腐败（测试看不出） | 内存序对齐 C++ + loom + Miri/TSan（M3） |
| **ZMTP/CURVE 线序**字节偏移漂移 | 与上游 C 节点互通断裂（仅跨实现测试可捕获） | greeting/CURVE 逐字节复刻 + 与上游二进制对拍（M7/M11） |
| **Windows poller 性能**（AFD/IOCP vs 手调 select） | 小消息高速率尾延迟差，威胁 95% | 早跑 `local_lat/thr`；`Poller` trait 留 `polling` 后端切换（M4/M14） |
| **零拷贝/VSM 退化** | 小消息堆分配、吞吐跌破 95% | union+VSM 保留 + `bytes` arena + 微基准专测 msg 构造路径（M2/M14） |
| **unsafe 预算被 C API 层撑爆** | >10% | 全部 FFI 漏斗到 `zmq-capi` + `read_pod`/`as_socket` 少数 helper；CI 比值门禁（M10/§7） |
| **errno/WSA 不一致** | 客户端错误处理路径与测试失败 | 统一经 `std::io::Error::last_os_error`；保留 zmq errno enum 映射 |
| **测试 harness 庞大**（security/monitoring 是 ~7 测试前置） | 阻塞安全/监控测试 | `zmq-testutil` 优先建（M1 起增量） |
| **PGM/NORM/TIPC/VMCI 缺失** | 功能 parity 回归 | 明示范围裁剪（与上游默认/Windows 一致）；需要时按 feature 增量补 |
| fork 支持缺失 | fork-after-ctx 应用破裂 | 显式决策（Windows 无需；Unix 按 `HAVE_FORK` 评估） |

---

## 12. CI / 工具链

- **矩阵**：`windows-latest`（主）+ `ubuntu-latest`；fuzz smoke + geiger 跑 `ubuntu-nightly`。
- **每 PR**：`fmt` / `clippy -D warnings` / `cargo test`（按 feature/平台门控）/ **unsafe 比值脚本（硬门禁）** / `// SAFETY:` 注释存在性检查 / `cargo deny` / `cargo audit`。
- **每 PR（性能）**：criterion inproc 基准 vs checkin 的 C++ 基线 JSON，比值 <0.95 失败；`critcmp` PR 间回归。
- **夜间/发布**：`cargo miri test`（zmq-msg/zmq-sys/zmq-pipe）、`loom`（ypipe/终止协议）、coverage-guided fuzz（Linux）、TCP local/remote 对拍上游二进制（固定机 + CPU 亲和）。
- **产物**：`libzmq_rust.{dll,lib}`/`.a` + `libzmq_rust` bin + `cbindgen` 生成的 `zmq.h`，附 ABI const 断言报告。

---

## 13. 明确的范围裁剪（Out of Scope / Deferred）

| 项 | 处置 | 理由 |
|---|---|---|
| PGM / NORM 多播 | 不做（可后续 feature `openpgm`/`norm` + `-sys` facade） | 上游默认关、重 FFI、几乎全部 unsafe 来源；威胁 <10% 预算 |
| TIPC | 不做（Linux 内核模块） | Windows 目标无关；机械克隆，需要时再补 |
| VMCI / VSOCK | 不做（VMware SDK / Linux AF_VSOCK） | 平台专属 |
| GSSAPI | feature `gssapi`（Linux+Kerberos），默认关 | 唯一真 FFI unsafe 集中处；CMake 在 WIN32 已丢 |
| WS / WSS | feature `ws`/`wss`，v1 后置（M15） | 非核心；需 rustls/sha1，先让核心稳定 |
| `devpoll`/`pollset`（Solaris/AIX poller） | 不做（回退 mio/poll） | mio 不覆盖；明示降级 |
| fork 支持 | 按 `HAVE_FORK` 评估（Unix） | Windows 无需 |

---

## 14. 附：可立即开始的第一步（M0 落地清单）

1. 在 `c:\Users\jack\Desktop\github\libzmq_rust` 建 `Cargo.toml`（virtual workspace）+ 上述 5 个 crate 骨架 + `[workspace.dependencies]` 锁定 §5 版本。
2. `rust-toolchain.toml`（stable）；`zmq-core` 顶部 `#![forbid(unsafe_code)]`；`zmq-msg`/`zmq-sys`/`zmq-pipe`/`zmq-capi` 允许 unsafe。
3. `xtask`：`gen-header`（cbindgen）/`unsafe-ratio`（tokei+rg 脚本）/`perf-compare`/`run-c-compat`。
4. CI 工作流（GitHub Actions 或本地脚本）：fmt/clippy/test/unsafe-ratio/deny/audit + perf 框架占位。
5. `zmq-capi` 先导出 `zmq_version`/`zmq_errno`/`zmq_strerror` 跑通 C ABI 链接与 `xtask` 对拍管线；`libzmq_rust` bin 打印 `zmq_version()` 作冒烟。
6. `zmq-testutil` 建 `TestContext` RAII guard + `SETTLE_TIME` + `bounce` 骨架，为后续测试铺路。

> 本方案中每个子系统的 C++ 源文件清单、关键抽象、Rust 映射、unsafe 热点与风险，均来自对 `src/` 的逐文件勘察，可作为各 Milestone 的详细设计输入直接展开。
