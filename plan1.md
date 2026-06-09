# libzmq_rust 下一步实施计划 (plan1.md)

> 基于 M0-M10 已完成的基础架构，规划从「骨架可用」到「端到端数据流通」的下一阶段实施路径。

---

## 0. 现状评估

### 已完成

| 层 | 状态 | 覆盖率 |
|---|---|---|
| 基础设施 (err/config/wire/z85/clock/blob) | ✅ 完成 | 100% |
| 消息层 (zmq-msg: Msg + VSM + metadata) | ✅ 完成 | 90% |
| 无锁管道 (zmq-pipe: yqueue/ypipe/dbuffer) | ✅ 完成 | 80% |
| Reactor (poller/signaler/io_thread/timers/mailbox/command) | ✅ 完成 | 70% |
| Actor/Ctx (context + slot 注册 + I/O 线程) | ✅ 完成 | 60% |
| 数据结构 (pipe/fq/lb/dist/trie/radix_tree) | ✅ 完成 | 90% |
| ZMTP 协议 (greeting/encoder/decoder/stream_engine/session) | ✅ 完成 | 50% |
| 传输层 (address/tcp_address/tcp_connecter/tcp_listener/inproc) | ✅ 完成 | 60% |
| 套接字类型 (socket_base + 12 种类型) | ✅ 完成 | 40% |
| C API (zmq_version/errno/strerror/ctx_new/term/socket/close/bind/connect) | ✅ 完成 | **9/97 = 9.3%** |

### 关键差距

1. **数据路径未打通**：`SocketBase.send()/recv()` 是 stub，只检查管道存在性，不实际传输数据
2. **inproc 数据流缺失**：inproc 端点注册存在，但没有 pipe 配对和数据交换
3. **TCP 数据流缺失**：connecter/listener 可以建立连接，但没有 engine 驱动 ZMTP 握手和数据收发
4. **C API 覆盖率低**：97 个函数只实现了 9 个，缺少 send/recv/msg/sockopt/poll 等核心函数
5. **setsockopt/getsockopt 缺失**：无法配置套接字选项（HWM、identity、subscribe 等）
6. **安全机制缺失**：NULL/PLAIN/CURVE 均未实现
7. **测试仅 170 个**：原始 libzmq 有 142 个测试文件，当前覆盖率为 0%

---

## 1. 优先级排序原则

**核心原则：先打通端到端数据流，再扩展 API 覆盖面**

```
P0 (阻塞性)：没有这些，任何真实数据都无法流通
P1 (关键)：   基本功能可用，能跑通简单场景
P2 (重要)：   覆盖主要 C API，能跑上游测试
P3 (增强)：   安全/高级特性/性能优化
```

---

## 2. 分阶段实施计划

### Phase 1: 打通 inproc 数据路径 (P0, 预估 1-2 周)

> **目标**：inproc PAIR 套接字能真正 send/recv 一条消息

这是最关键的一步。没有数据流通，所有上层 API 都是空壳。

#### 1.1 完善 SocketBase 内部数据通路

**文件**: `crates/zmq-core/src/socket_base.rs`

- [ ] `send()` 实际将 Msg 写入 pipe 的 ypipe writer 端
- [ ] `recv()` 实际从 pipe 的 ypipe reader 端读取 Msg
- [ ] 实现 HWM (高水位标记) 背压：send 时检查对端 pipe 的 msgs_read vs msgs_written
- [ ] 实现 `ZMQ_DONTWAIT` / `ZMQ_SNDMORE` flags
- [ ] 实现 `ZMQ_RCVMORE` 状态跟踪

#### 1.2 实现 inproc pipe 配对

**文件**: `crates/zmq-core/src/inproc.rs` (扩展)

- [ ] `InprocConnect::pair()` — 当 bind + connect 匹配时，创建一对 ypipe (A→B, B→A)
- [ ] 将 ypipe 的 writer/reader 分别注入两端的 SocketBase
- [ ] 处理 HWM 协商 (取两端 HWM 的较小值)
- [ ] 处理 identity 交换

#### 1.3 集成测试：inproc PAIR send/recv

**文件**: `tests/test_inproc_pair.rs`

- [ ] 创建 ctx → PAIR socket A bind("inproc://test") → PAIR socket B connect("inproc://test")
- [ ] A.send("hello") → B.recv() == "hello"
- [ ] B.send("world") → A.recv() == "world"
- [ ] 多帧消息测试 (ZMQ_SNDMORE)
- [ ] HWM 背压测试

#### 1.4 扩展到其他 inproc 模式

- [ ] PUSH/PULL inproc
- [ ] PUB/SUB inproc (需要订阅过滤)
- [ ] REQ/REP inproc (需要状态机)
- [ ] DEALER/ROUTER inproc

**验收标准**：inproc 模式下 PAIR/PUSH/PULL/PUB/SUB/REQ/REP/DEALER/ROUTER 全部能 send/recv

---

### Phase 2: C API 核心数据函数 (P0, 预估 1-2 周)

> **目标**：通过 C ABI 能 send/recv 消息，C 程序可以链接 libzmq_rust

#### 2.1 zmq_msg_* 函数族 (14 个函数)

**文件**: `crates/zmq-capi/src/capi.rs` (扩展)

需要定义 `#[repr(C)] zmq_msg_t` (64 字节) 并实现：

| 函数 | 优先级 | 说明 |
|---|---|---|
| `zmq_msg_init` | P0 | 初始化空消息 |
| `zmq_msg_init_size` | P0 | 初始化指定大小消息 |
| `zmq_msg_close` | P0 | 释放消息 |
| `zmq_msg_data` | P0 | 获取数据指针 |
| `zmq_msg_size` | P0 | 获取大小 |
| `zmq_msg_send` | P0 | 发送消息 |
| `zmq_msg_recv` | P0 | 接收消息 |
| `zmq_msg_more` | P0 | 检查 MORE 标志 |
| `zmq_msg_copy` | P1 | 复制消息 |
| `zmq_msg_move` | P1 | 移动消息 |
| `zmq_msg_get` | P1 | 获取属性 |
| `zmq_msg_set` | P1 | 设置属性 |
| `zmq_msg_gets` | P1 | 获取元数据属性 |
| `zmq_msg_init_data` | P2 | 零拷贝初始化 (需要 unsafe) |

**关键设计**：
- `zmq_msg_t` 必须是 64 字节 `#[repr(C)]` struct
- 内部存储 `Msg` 的 tag + union (VSM 内联 / 堆指针)
- 需要 `const` size 断言确保 ABI 兼容
- `zmq_msg_init_data` 的 `ffn` 回调需要 unsafe

#### 2.2 zmq_send / zmq_recv (3 个函数)

| 函数 | 说明 |
|---|---|
| `zmq_send(s, buf, len, flags)` | 从 buffer 发送 |
| `zmq_send_const(s, buf, len, flags)` | 从常量 buffer 发送 |
| `zmq_recv(s, buf, len, flags)` | 接收到 buffer |

#### 2.3 zmq_setsockopt / zmq_getsockopt (2 个函数)

**文件**: `crates/zmq-core/src/options.rs` (扩展 set/get 逻辑)

需要实现 option dispatch，按优先级：

| Option | ID | 优先级 |
|---|---|---|
| `ZMQ_SUBSCRIBE` | 6 | P0 (SUB 必需) |
| `ZMQ_UNSUBSCRIBE` | 7 | P0 (SUB 必需) |
| `ZMQ_TYPE` | 16 | P0 (只读) |
| `ZMQ_RCVMORE` | 13 | P0 (只读) |
| `ZMQ_SNDHWM` | 23 | P0 |
| `ZMQ_RCVHWM` | 24 | P0 |
| `ZMQ_IDENTITY` | 5 | P1 |
| `ZMQ_LINGER` | 17 | P1 |
| `ZMQ_FD` | 14 | P1 (只读) |
| `ZMQ_EVENTS` | 15 | P1 (只读) |
| `ZMQ_ROUTER_MANDATORY` | 33 | P1 |
| `ZMQ_IMMEDIATE` | 39 | P1 |
| 其余 ~70 个 option | 各种 | P2 |

#### 2.4 上下文相关函数 (4 个)

| 函数 | 说明 |
|---|---|
| `zmq_ctx_set(ctx, option, value)` | 设置上下文选项 |
| `zmq_ctx_get(ctx, option)` | 获取上下文选项 |
| `zmq_ctx_shutdown(ctx)` | 非阻塞关闭 |
| `zmq_has(capability)` | 查询能力 |

**验收标准**：C 程序可以 `#include "zmq.h"` 链接 `libzmq_rust.dll`，完成 inproc PAIR send/recv

---

### Phase 3: TCP 数据路径 (P1, 预估 2-3 周)

> **目标**：TCP PAIR 套接字能真正 send/recv，包括 ZMTP 握手

#### 3.1 TCP 连接建立 + ZMTP 握手

**文件**: `crates/zmq-core/src/tcp_connecter.rs` (扩展), `crates/zmq-core/src/tcp_listener.rs` (扩展)

- [ ] listener accept → 创建 StreamEngine → 驱动 greeting 交换
- [ ] connecter connect → 创建 StreamEngine → 驱动 greeting 交换
- [ ] greeting 完成后，engine 进入 Ready 状态
- [ ] 创建 pipe 对 (session ↔ socket)

#### 3.2 数据读写循环

**文件**: `crates/zmq-core/src/stream_engine.rs` (扩展)

- [ ] `in_event()` — 从 fd 读取数据 → 喂给 decoder → 产出 Msg → 写入 pipe
- [ ] `out_event()` — 从 pipe 读取 Msg → 喂给 encoder → 写入 fd
- [ ] 处理 `WouldBlock` / `EAGAIN`
- [ ] 处理连接断开 / 错误

#### 3.3 I/O 线程集成

**文件**: `crates/zmq-core/src/io_thread.rs` (扩展)

- [ ] 将 StreamEngine 注册到 mio poller
- [ ] 实现 read/write 事件驱动循环
- [ ] 处理 backpressure (HWM 触发停止读/写)

#### 3.4 集成测试：TCP PAIR send/recv

**文件**: `tests/test_tcp_pair.rs`

- [ ] PAIR bind("tcp://127.0.0.1:*") → PAIR connect → send/recv
- [ ] 大消息测试 (> VSM 33 字节)
- [ ] 多帧消息测试
- [ ] 重连测试

**验收标准**：TCP 模式下 PAIR/PUSH/PULL 能 send/recv，包括 ZMTP 握手

---

### Phase 4: PUB/SUB 订阅过滤 (P1, 预估 1 周)

> **目标**：PUB/SUB 能按 topic 过滤消息

#### 4.1 订阅树集成

**文件**: `crates/zmq-core/src/socket_types.rs` (扩展 SubSocket/XsubSocket)

- [ ] SUB socket subscribe/unsubscribe → 更新 trie
- [ ] PUB socket send → 用 trie.check() 过滤匹配的 pipe
- [ ] XPUB 接收订阅/取消订阅消息
- [ ] 集成测试：多 topic、多 subscriber

**验收标准**：PUB/SUB inproc + TCP 模式下 topic 过滤正确

---

### Phase 5: zmq_poll + zmq_proxy (P2, 预估 1-2 周)

> **目标**：实现 I/O 多路复用和代理

#### 5.1 zmq_poll

**文件**: `crates/zmq-capi/src/capi.rs` (扩展)

- [ ] 定义 `#[repr(C)] zmq_pollitem_t`
- [ ] 实现 `zmq_poll(items, nitems, timeout)` — 混合 zmq socket + raw fd
- [ ] 实现 socket 的 `ZMQ_FD` 通知机制

#### 5.2 zmq_proxy

**文件**: `crates/zmq-core/src/proxy.rs` (新建)

- [ ] 实现 proxy 状态机 (7-poller 背压)
- [ ] 实现 `zmq_proxy(frontend, backend, capture)`
- [ ] 实现 `zmq_proxy_steerable` (PAUSE/RESUME/TERMINATE/STATISTICS)

**验收标准**：`test_proxy`、`test_poller` 通过

---

### Phase 6: 安全机制 (P2, 预估 2-3 周)

> **目标**：NULL/PLAIN/CURVE 安全握手

#### 6.1 NULL 机制

- [ ] 实现 NULL 握手 (READY/ERROR 命令交换)
- [ ] 集成测试

#### 6.2 PLAIN 机制

- [ ] 实现 PLAIN 用户名/密码交换
- [ ] 集成测试

#### 6.3 CURVE 机制

- [ ] 实现 CurveZMQ 握手 (HELLO/WELCOME/INITIATE/READY)
- [ ] 使用 `crypto_box` crate 的 `SalsaBox`
- [ ] 实现 `zmq_curve_keypair` / `zmq_curve_public`
- [ ] 集成测试 + 与上游 C 实现对拍

**验收标准**：`test_security_null`、`test_security_plain`、`test_security_curve` 通过

---

### Phase 7: 剩余 C API + 兼容性 (P2, 预估 2 周)

> **目标**：C API 覆盖率 > 80%

#### 7.1 辅助函数

| 函数族 | 数量 | 说明 |
|---|---|---|
| `zmq_z85_encode/decode` | 2 | 已有 Rust 实现，需 C ABI 包装 |
| `zmq_atomic_counter_*` | 6 | 原子计数器 |
| `zmq_timers_*` | 8 | 已有 Rust 实现，需 C ABI 包装 |
| `zmq_stopwatch_*` | 3 | 计时器 |
| `zmq_sleep` | 1 | 睡眠 |
| `zmq_threadstart/close` | 2 | 线程管理 |
| `zmq_init/term/destroy` | 3 | 兼容旧 API |
| `zmq_unbind/disconnect` | 2 | 解绑/断开 |
| `zmq_sendmsg/recvmsg` | 2 | 兼容旧 API |
| `zmq_sendiov/recviov` | 2 | iovec 收发 |
| `zmq_socket_monitor` | 1 | 套接字监控 |
| `zmq_device` | 1 | 兼容旧 API |

#### 7.2 C 兼容性测试

- [ ] 用 cbindgen 生成 `zmq.h`
- [ ] 编译上游 C 测试程序链接 `libzmq_rust.dll`
- [ ] 运行 `test_pair_inproc`、`test_reqrep_inproc` 等基础测试

**验收标准**：C API 覆盖率 > 80%，基础 C 测试通过

---

### Phase 8: 测试套件移植 (P3, 预估 4+ 周)

> **目标**：移植上游 142 个测试文件中的适用子集

#### 8.1 优先级排序

| 优先级 | 测试类别 | 数量 | 依赖 |
|---|---|---|---|
| P0 | reqrep/dealer-router/spec | 18 | Phase 1-2 |
| P0 | transport: tcp/inproc/pair | 22 | Phase 1-3 |
| P1 | pubsub/xpub/xsub | 14 | Phase 4 |
| P1 | message api/flags/metadata | 11 | Phase 2 |
| P1 | ctx options/lifecycle | 7 | Phase 2 |
| P2 | security NULL/PLAIN/CURVE | 6 | Phase 6 |
| P2 | proxy/device | 6 | Phase 5 |
| P2 | poller/timers | 7 | Phase 5 |
| P3 | monitor/events | 1 | Phase 7 |
| P3 | stream/raw | 11 | Phase 3 |
| 排除 | tipc/vsock/vmci/gssapi | ~24 | 不适用 Windows |

#### 8.2 测试基础设施

**文件**: `crates/zmq-testutil/` (新建)

- [ ] `TestContext` RAII guard
- [ ] `bounce` / `s_send_seq` / `s_recv_seq` helpers
- [ ] `bind_loopback_ipv4/ipv6`
- [ ] `SETTLE_TIME` 常量
- [ ] mock ZMTP greeting 字节数组

---

### Phase 9: 性能基准 (P3, 预估 1-2 周)

> **目标**：验证性能 ≥ C++ 版本的 95%

- [ ] 移植 `inproc_lat` / `inproc_thr` perf 驱动
- [ ] 移植 `local_lat` / `local_thr` perf 驱动
- [ ] criterion 微基准 (msg 构造/析构、radix_tree)
- [ ] 与上游 C++ 基线对拍

---

## 3. 关键路径图

```
Phase 1 (inproc 数据路径)
    │
    ├──→ Phase 2 (C API 核心函数)  ──→ Phase 7 (剩余 C API)
    │         │                              │
    │         └──→ Phase 5 (poll/proxy)      └──→ Phase 8 (测试移植)
    │
    ├──→ Phase 3 (TCP 数据路径) ──→ Phase 6 (安全机制)
    │
    └──→ Phase 4 (PUB/SUB 过滤)
                                          Phase 9 (性能基准) ←── 所有 Phase
```

**关键路径**：Phase 1 → Phase 2 → Phase 3 → Phase 6 → Phase 8

---

## 4. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| inproc pipe 配对时序复杂 | Phase 1 延期 | 先用 Mutex+channel 简化实现，后续优化为 ypipe |
| zmq_msg_t 64 字节 ABI 不一致 | C 程序链接失败 | `const_assert!(size_of::<zmq_msg_t>() == 64)` 编译期断言 |
| TCP engine 与 mio 集成困难 | Phase 3 延期 | 先用 blocking I/O + 独立线程，后续迁移到 mio |
| CURVE 线序字节偏移漂移 | 与上游互通断裂 | 逐字节对拍上游 C 实现 |
| 递归 mutex 问题 | 死锁 | 审计所有 re-entrant lock 点并重构 |

---

## 5. 立即开始的第一步

### Phase 1.1: 完善 SocketBase 数据通路

1. 修改 `SocketBase.send()` — 将 Msg 写入 pipe 的 writer 端
2. 修改 `SocketBase.recv()` — 从 pipe 的 reader 端读取 Msg
3. 实现 `ZMQ_DONTWAIT` / `ZMQ_SNDMORE` flags
4. 添加 `test_socket_send_recv` 单元测试

### Phase 1.2: 实现 inproc pipe 配对

1. 扩展 `InprocRegistry` — bind+connect 匹配时创建 ypipe 对
2. 将 ypipe writer/reader 注入两端 SocketBase
3. 添加 `test_inproc_pair_send_recv` 集成测试

### Phase 2.1: 定义 zmq_msg_t 并实现 zmq_msg_init/send/recv

1. 在 `zmq-capi` 中定义 `#[repr(C)] struct zmq_msg_t` (64 字节)
2. 实现 `zmq_msg_init` / `zmq_msg_init_size` / `zmq_msg_close`
3. 实现 `zmq_msg_data` / `zmq_msg_size` / `zmq_msg_more`
4. 实现 `zmq_msg_send` / `zmq_msg_recv`
5. 添加 `test_msg_api` 测试

---

## 6. 工作量估算

| Phase | 预估工作量 | 前置依赖 |
|---|---|---|
| Phase 1: inproc 数据路径 | 1-2 周 | — |
| Phase 2: C API 核心函数 | 1-2 周 | Phase 1 |
| Phase 3: TCP 数据路径 | 2-3 周 | Phase 1 |
| Phase 4: PUB/SUB 过滤 | 1 周 | Phase 1 |
| Phase 5: poll/proxy | 1-2 周 | Phase 2 |
| Phase 6: 安全机制 | 2-3 周 | Phase 3 |
| Phase 7: 剩余 C API | 2 周 | Phase 2 |
| Phase 8: 测试移植 | 4+ 周 | Phase 1-7 |
| Phase 9: 性能基准 | 1-2 周 | Phase 1-8 |
| **总计** | **15-22 周** | |

---

## 7. 成功标准

1. **功能**：inproc + TCP 模式下，PAIR/PUSH/PULL/PUB/SUB/REQ/REP/DEALER/ROUTER 全部能 send/recv
2. **C API**：覆盖率 > 80% (78/97 函数)
3. **测试**：移植上游 50+ 个测试文件并通过
4. **安全**：NULL/PLAIN/CURVE 握手正确
5. **性能**：inproc_lat/inproc_thr ≥ C++ 版本的 95%
6. **unsafe**：首方 unsafe < 10%，zmq-core 保持 `#![forbid(unsafe_code)]`
