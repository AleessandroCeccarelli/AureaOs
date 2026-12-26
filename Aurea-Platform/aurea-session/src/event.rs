/// Lifecycle transitions reported by the active system seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    Pause,
    Activate,
}
