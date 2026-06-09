pub const ZMQ_VERSION_MAJOR: i32 = 4;
pub const ZMQ_VERSION_MINOR: i32 = 3;
pub const ZMQ_VERSION_PATCH: i32 = 5;

pub const ZMQ_MAX_VSM_SIZE: usize = 33;

pub const ZMQ_MSG_MORE: i32 = 1;
pub const ZMQ_MSG_SHARED: i32 = 128;

pub const ZMQ_HAUSNUMERO: i32 = 156_384_712;

pub const ZMQ_IO_THREADS: i32 = 1;
pub const ZMQ_MAX_SOCKETS: i32 = 2;
pub const ZMQ_SOCKET_LIMIT: i32 = 3;
pub const ZMQ_THREAD_PRIORITY: i32 = 3;
pub const ZMQ_THREAD_SCHED_POLICY: i32 = 4;
pub const ZMQ_MAX_MSGSZ: i32 = 5;
pub const ZMQ_MSG_T_SIZE: i32 = 6;
pub const ZMQ_THREAD_AFFINITY_CPU_ADD: i32 = 7;
pub const ZMQ_THREAD_AFFINITY_CPU_REMOVE: i32 = 8;
pub const ZMQ_THREAD_NAME_PREFIX: i32 = 9;

pub const ZMQ_IO_THREADS_DFLT: i32 = 1;
pub const ZMQ_MAX_SOCKETS_DFLT: i32 = 1023;
pub const ZMQ_THREAD_PRIORITY_DFLT: i32 = -1;
pub const ZMQ_THREAD_SCHED_POLICY_DFLT: i32 = -1;

pub const ZMQ_MAX_MSGSZ_DFLT: usize = i32::MAX as usize;

pub const ZMQ_POLLITEMS_DFLT: usize = 16;

pub const ZMQ_HWM_DFLT: i32 = 1000;
pub const ZMQ_RATE_DFLT: i32 = 100;
pub const ZMQ_RECOVERY_IVL_DFLT: i32 = 10000;
pub const ZMQ_SNDBUF_DFLT: i32 = 0;
pub const ZMQ_RCVBUF_DFLT: i32 = 0;
pub const ZMQ_TOS_DFLT: i32 = 0;
pub const ZMQ_LINGER_DFLT: i32 = -1;
pub const ZMQ_RECONNECT_IVL_DFLT: i32 = 100;
pub const ZMQ_RECONNECT_IVL_MAX_DFLT: i32 = 0;
pub const ZMQ_BACKLOG_DFLT: i32 = 100;
pub const ZMQ_MULTICAST_HOPS_DFLT: i32 = 1;
pub const ZMQ_RCVTIMEO_DFLT: i32 = -1;
pub const ZMQ_SNDTIMEO_DFLT: i32 = -1;
pub const ZMQ_IPV6_DFLT: i32 = 0;
pub const ZMQ_IMMEDIATE_DFLT: i32 = 0;
pub const ZMQ_HEARTBEAT_IVL_DFLT: i32 = 0;
pub const ZMQ_HEARTBEAT_TIMEOUT_DFLT: i32 = 0;
pub const ZMQ_HEARTBEAT_TTL_DFLT: i32 = 0;
pub const ZMQ_CONNECT_TIMEOUT_DFLT: i32 = 0;
pub const ZMQ_TCP_MAXRT_DFLT: i32 = 0;
pub const ZMQ_HANDSHAKE_IVL_DFLT: i32 = 30000;
pub const ZMQ_IN_BATCH_SIZE_DFLT: i32 = 8192;
pub const ZMQ_OUT_BATCH_SIZE_DFLT: i32 = 8192;

pub const ZMQ_PAIR: i32 = 0;
pub const ZMQ_PUB: i32 = 1;
pub const ZMQ_SUB: i32 = 2;
pub const ZMQ_REQ: i32 = 3;
pub const ZMQ_REP: i32 = 4;
pub const ZMQ_DEALER: i32 = 5;
pub const ZMQ_ROUTER: i32 = 6;
pub const ZMQ_PULL: i32 = 7;
pub const ZMQ_PUSH: i32 = 8;
pub const ZMQ_XPUB: i32 = 9;
pub const ZMQ_XSUB: i32 = 10;
pub const ZMQ_STREAM: i32 = 11;

pub const ZMQ_SERVER: i32 = 12;
pub const ZMQ_CLIENT: i32 = 13;
pub const ZMQ_RADIO: i32 = 14;
pub const ZMQ_DISH: i32 = 15;
pub const ZMQ_GATHER: i32 = 16;
pub const ZMQ_SCATTER: i32 = 17;
pub const ZMQ_DGRAM: i32 = 18;
pub const ZMQ_PEER: i32 = 19;
pub const ZMQ_CHANNEL: i32 = 20;

pub const ZMQ_NULL: i32 = 0;
pub const ZMQ_PLAIN: i32 = 1;
pub const ZMQ_CURVE: i32 = 2;
pub const ZMQ_GSSAPI: i32 = 3;

pub const FD_SETSIZE: usize = 1024;
