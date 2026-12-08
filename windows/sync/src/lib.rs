//! Stream sync: a host shares a code, followers join it and their player keeps to the host's
//! channel, pause and position. The position is the picture's time on the broadcaster's clock.

pub mod clock;
pub mod follow;
pub mod local;
pub mod protocol;

pub use clock::ClockSync;
pub use follow::{Action, Follower, Playing, Sync};
pub use local::Local;
pub use protocol::{HostState, MAIN, Message, View};
