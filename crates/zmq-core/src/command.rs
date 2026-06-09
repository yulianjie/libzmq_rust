#[derive(Debug, Clone)]
pub enum Command {
    Stop,
    ActivateWrite { msgs_read: u64 },
    ActivateRead,
    PipeTerm { pipe_id: usize },
    PipeTermAck,
    OwnOwned { object_id: usize },
    AttachEngine { engine_id: usize },
    BindPipe { pipe_id: usize },
    InEvent,
    OutEvent,
    TimerEvent { timer_id: u64 },
}
