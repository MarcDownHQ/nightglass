//! Stream sync: a host shares a code, followers join it and their player keeps to the host's
//! channel, pause and position. The position is the picture's time on the broadcaster's clock.

pub mod chunk;
pub mod clock;
pub mod follow;
pub mod local;
pub mod protocol;
pub mod session;

pub use clock::ClockSync;
pub use follow::{Action, Follower, Playing, Sync};
pub use local::Local;
pub use chunk::{CHUNK_MAX, Flow, Framed, read_chunk, write_chunk};
pub use protocol::{Chunk, Grid, HAVE_MAX, HostState, MAIN, Message, StreamRef, View, tile, tile_index};
pub use session::{Coop, JoinError, LocalView, Player, Pool, Reason, Role, Session, Shown, ShownView, Sink, State, Status, Upload, parse_code, settings};
pub use wyrmyon_link::{Relays, Settings};
