//! A follower's player kept on the host's position: a jump when far off, a slightly faster or
//! slower picture when close, nothing once within a few frames.

/// Beyond this, a jump: catching up by speed would take more than a minute.
pub const SEEK_BEYOND: i64 = 2_000;
/// Beyond this, the speed changes until the gap is under `SETTLED`.
pub const CORRECT_BEYOND: i64 = 80;
pub const SETTLED: i64 = 30;
pub const SLOWER: f64 = 0.97;
pub const FASTER: f64 = 1.03;
/// While the host is paused, how far off the paused picture may be.
const PAUSED_OFF: i64 = 250;
/// After a jump, how long the player gets to land before the gap counts again.
const LANDING: i64 = 3_000;
/// After a pause asked for, how long before asking again.
const PAUSE_AGAIN: i64 = 2_000;
/// The last of the cache is still arriving: never jump that close to its end.
const EDGE: i64 = 500;

/// What the follower's player shows, as last reported. Times are milliseconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Playing {
    /// On the broadcaster's clock, as reported at `at`; None without one.
    pub absolute: Option<i64>,
    /// The follower's clock when reported.
    pub at: i64,
    pub paused: bool,
    /// Where it can jump to without leaving its cache, on the broadcaster's clock; None when unknown.
    pub reach: Option<(i64, i64)>,
}

impl Playing {
    /// Where the picture is at `now`, running at `speed` since it was reported.
    #[must_use]
    pub fn absolute_at(&self, now: i64, speed: f64) -> Option<i64> {
        let absolute = self.absolute?;
        if self.paused {
            return Some(absolute);
        }
        Some(absolute.saturating_add((now.saturating_sub(self.at) as f64 * speed) as i64))
    }

    fn reaches(&self, target: i64) -> bool {
        self.reach.is_none_or(|(start, end)| start <= target && target <= end.saturating_sub(EDGE))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// To this time on the broadcaster's clock.
    Seek(i64),
    Speed(f64),
    Pause(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sync {
    /// Nothing to compare yet: no position on one side or the other.
    Waiting,
    Following,
    /// The host's picture is outside what this player can reach.
    OutOfReach,
}

#[derive(Debug)]
pub struct Follower {
    speed: f64,
    landing_until: i64,
    pause_asked: Option<(bool, i64)>,
}

impl Default for Follower {
    fn default() -> Self {
        Self { speed: 1.0, landing_until: i64::MIN, pause_asked: None }
    }
}

impl Follower {
    /// The speed it last set.
    #[must_use]
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Back to normal speed, when it stops following.
    pub fn release(&mut self) -> Option<Action> {
        self.landing_until = i64::MIN;
        self.pause_asked = None;
        self.set_speed(1.0)
    }

    fn set_speed(&mut self, speed: f64) -> Option<Action> {
        if self.speed == speed {
            return None;
        }
        self.speed = speed;
        Some(Action::Speed(speed))
    }

    /// One look at both sides at `now` (the follower's clock): `target` is the host's position now, on
    /// the broadcaster's clock.
    pub fn step(&mut self, target: Option<i64>, host_paused: bool, own: &Playing, now: i64) -> (Vec<Action>, Sync) {
        let mut actions = Vec::new();
        let (Some(target), Some(position)) = (target, own.absolute_at(now, self.speed)) else {
            actions.extend(self.release());
            return (actions, Sync::Waiting);
        };
        if own.paused == host_paused {
            self.pause_asked = None;
        } else if self.pause_asked.is_none_or(|(asked, when)| asked != host_paused || now.saturating_sub(when) >= PAUSE_AGAIN) {
            self.pause_asked = Some((host_paused, now));
            actions.push(Action::Pause(host_paused));
        }
        if now < self.landing_until {
            return (actions, Sync::Following);
        }
        let error = position.saturating_sub(target);
        if host_paused || error.saturating_abs() > SEEK_BEYOND {
            actions.extend(self.set_speed(1.0));
            if error.saturating_abs() <= if host_paused { PAUSED_OFF } else { SEEK_BEYOND } {
                return (actions, Sync::Following);
            }
            if !own.reaches(target) {
                return (actions, Sync::OutOfReach);
            }
            self.landing_until = now.saturating_add(LANDING);
            actions.push(Action::Seek(target));
            return (actions, Sync::Following);
        }
        let speed = if self.speed == 1.0 {
            match error {
                e if e > CORRECT_BEYOND => SLOWER,
                e if e < -CORRECT_BEYOND => FASTER,
                _ => 1.0,
            }
        } else if error.saturating_abs() <= SETTLED || (error > 0) != (self.speed < 1.0) {
            1.0
        } else {
            self.speed
        };
        actions.extend(self.set_speed(speed));
        (actions, Sync::Following)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player on a broadcaster's clock: its picture runs at its speed, a jump lands at once.
    struct FakePlayer {
        absolute: f64,
        speed: f64,
        paused: bool,
        reach: (i64, i64),
        seeks: usize,
        speeds: Vec<f64>,
    }

    impl FakePlayer {
        fn at(absolute: i64) -> Self {
            Self { absolute: absolute as f64, speed: 1.0, paused: false, reach: (0, i64::MAX / 2), seeks: 0, speeds: Vec::new() }
        }

        fn playing(&self, now: i64) -> Playing {
            Playing { absolute: Some(self.absolute as i64), at: now, paused: self.paused, reach: Some(self.reach) }
        }

        fn apply(&mut self, actions: &[Action]) {
            for action in actions {
                match *action {
                    Action::Seek(to) => {
                        self.absolute = to as f64;
                        self.seeks += 1;
                    }
                    Action::Speed(speed) => {
                        self.speed = speed;
                        self.speeds.push(speed);
                    }
                    Action::Pause(paused) => self.paused = paused,
                }
            }
        }

        fn advance(&mut self, ms: i64) {
            if !self.paused {
                self.absolute += ms as f64 * self.speed;
            }
        }
    }

    const TICK: i64 = 250;

    /// The host plays from `host_start` without a pause; the follower is stepped every tick for `ms`.
    fn run(follower: &mut Follower, player: &mut FakePlayer, host_start: i64, ms: i64) -> Sync {
        let mut sync = Sync::Waiting;
        let mut now = 0;
        while now <= ms {
            let (actions, s) = follower.step(Some(host_start + now), false, &player.playing(now), now);
            sync = s;
            player.apply(&actions);
            player.advance(TICK);
            now += TICK;
        }
        sync
    }

    fn error(player: &FakePlayer, host_start: i64, ms: i64) -> i64 {
        player.absolute as i64 - (host_start + ms + TICK)
    }

    #[test]
    fn far_behind_it_jumps_once_to_the_host() {
        let mut player = FakePlayer::at(1_000_000);
        let mut follower = Follower::default();
        assert_eq!(run(&mut follower, &mut player, 1_010_000, 10_000), Sync::Following);
        assert_eq!(player.seeks, 1);
        assert!(error(&player, 1_010_000, 10_000).abs() <= CORRECT_BEYOND);
    }

    #[test]
    fn a_little_behind_it_speeds_up_then_settles_back_to_normal_speed() {
        let mut player = FakePlayer::at(1_000_000);
        let mut follower = Follower::default();
        run(&mut follower, &mut player, 1_000_500, 30_000);
        assert_eq!(player.seeks, 0);
        assert_eq!(player.speeds, [FASTER, 1.0]);
        assert!(error(&player, 1_000_500, 30_000).abs() <= SETTLED);
    }

    #[test]
    fn a_little_ahead_it_slows_down() {
        let mut player = FakePlayer::at(1_000_300);
        let mut follower = Follower::default();
        run(&mut follower, &mut player, 1_000_000, 20_000);
        assert_eq!(player.speeds, [SLOWER, 1.0]);
        assert!(error(&player, 1_000_000, 20_000).abs() <= SETTLED);
    }

    #[test]
    fn within_a_few_frames_nothing_changes() {
        let mut player = FakePlayer::at(1_000_060);
        let mut follower = Follower::default();
        run(&mut follower, &mut player, 1_000_000, 5_000);
        assert!(player.speeds.is_empty());
    }

    #[test]
    fn a_gap_hovering_around_the_threshold_does_not_flap() {
        let mut follower = Follower::default();
        let mut changes = 0;
        for (i, off) in [85, 75, 82, 70, 79, 40].into_iter().enumerate() {
            let now = i as i64 * TICK;
            let own = Playing { absolute: Some(1_000_000 + now + off), at: now, paused: false, reach: None };
            let (actions, _) = follower.step(Some(1_000_000 + now), false, &own, now);
            changes += actions.len();
        }
        assert_eq!(changes, 1);
        assert_eq!(follower.speed(), SLOWER);
    }

    #[test]
    fn a_host_out_of_the_cache_is_out_of_reach_and_nothing_jumps() {
        let mut player = FakePlayer::at(1_000_000);
        player.reach = (990_000, 1_005_000);
        let mut follower = Follower::default();
        assert_eq!(run(&mut follower, &mut player, 1_030_000, 2_000), Sync::OutOfReach);
        assert_eq!(player.seeks, 0);
        assert_eq!(follower.speed(), 1.0);
        let mut follower = Follower::default();
        let mut player = FakePlayer::at(1_000_000);
        player.reach = (990_000, 1_005_000);
        assert_eq!(run(&mut follower, &mut player, 1_004_800, 0), Sync::OutOfReach);
    }

    #[test]
    fn a_paused_host_pauses_the_follower_on_its_picture() {
        let mut player = FakePlayer::at(1_000_000);
        let mut follower = Follower::default();
        let (actions, sync) = follower.step(Some(1_003_000), true, &player.playing(0), 0);
        assert_eq!(sync, Sync::Following);
        assert_eq!(actions, [Action::Pause(true), Action::Seek(1_003_000)]);
        player.apply(&actions);
        let (actions, _) = follower.step(Some(1_003_000), true, &player.playing(4_000), 4_000);
        assert!(actions.is_empty());
        let (actions, _) = follower.step(Some(1_003_000), false, &player.playing(4_250), 4_250);
        assert_eq!(actions, [Action::Pause(false)]);
    }

    #[test]
    fn a_pause_not_yet_seen_is_asked_again_only_after_a_while() {
        let own = |at| Playing { absolute: Some(1_000_000), at, paused: false, reach: None };
        let mut follower = Follower::default();
        assert_eq!(follower.step(Some(1_000_000), true, &own(0), 0).0, [Action::Pause(true)]);
        assert!(follower.step(Some(1_000_000), true, &own(1_000), 1_000).0.is_empty());
        assert_eq!(follower.step(Some(1_000_000), true, &own(PAUSE_AGAIN), PAUSE_AGAIN).0, [Action::Pause(true)]);
    }

    #[test]
    fn without_a_position_it_waits_at_normal_speed() {
        let mut follower = Follower::default();
        let own = Playing { absolute: Some(1_000_000), at: 0, paused: false, reach: None };
        follower.step(Some(1_000_500), false, &own, 0);
        assert_eq!(follower.speed(), FASTER);
        let (actions, sync) = follower.step(None, false, &own, 250);
        assert_eq!((actions.as_slice(), sync), ([Action::Speed(1.0)].as_slice(), Sync::Waiting));
        let blind = Playing { absolute: None, ..own };
        assert_eq!(follower.step(Some(1_000_500), false, &blind, 500), (vec![], Sync::Waiting));
    }

    #[test]
    fn extreme_times_neither_panic_nor_wrap() {
        let mut follower = Follower::default();
        let own = Playing { absolute: Some(i64::MAX - 1), at: i64::MIN, paused: false, reach: Some((i64::MIN + 1_000, i64::MIN + 2_000)) };
        let (actions, sync) = follower.step(Some(i64::MIN), false, &own, i64::MAX);
        assert_eq!((actions.as_slice(), sync), ([].as_slice(), Sync::OutOfReach));
        let own = Playing { absolute: Some(i64::MIN), at: 0, paused: true, reach: None };
        let (actions, _) = follower.step(Some(i64::MAX), true, &own, i64::MAX);
        assert_eq!(actions, [Action::Seek(i64::MAX)]);
    }

    #[test]
    fn a_released_follower_is_back_at_normal_speed() {
        let mut follower = Follower::default();
        assert_eq!(follower.release(), None);
        let own = Playing { absolute: Some(1_000_000), at: 0, paused: false, reach: None };
        follower.step(Some(999_000), false, &own, 0);
        assert_eq!(follower.release(), Some(Action::Speed(1.0)));
    }
}
