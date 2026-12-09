//! Stream sync: a host shares a code, followers join it and their player keeps to the host's
//! channel, pause and position. The position is the picture's time on the broadcaster's clock.

pub mod clock;
pub mod follow;
pub mod local;
pub mod protocol;
pub mod session;

pub use clock::ClockSync;
pub use follow::{Action, Follower, Playing, Sync};
pub use local::Local;
pub use protocol::{Grid, HostState, MAIN, Message, StreamRef, View, tile, tile_index};
pub use session::{JoinError, LocalView, Player, Reason, Role, Session, Shown, ShownView, State, Status, parse_code, settings};
pub use wyrmyon_link::{Relays, Settings};
