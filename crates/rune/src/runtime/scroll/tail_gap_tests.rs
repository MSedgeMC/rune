use super::*;
use crate::el::{col, el};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    TailGapIf,
    TailGap,
    FarFromBottomIf,
}

struct State {
    mode: Mode,
    margin: f32,
    content_h: f32,
    stick_bottom: bool,
    rebuild_on_report: bool,
    show_jump: bool,
    reports: Vec<bool>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            mode: Mode::TailGapIf,
            margin: 120.0,
            content_h: 2400.0,
            stick_bottom: true,
            rebuild_on_report: false,
            show_jump: false,
            reports: Vec::new(),
        }
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let spec = if s.stick_bottom { ScrollSpec::stick_bottom() } else { ScrollSpec::default() };
    let base = col().key("scroll").size(200.0, 800.0).scroll(spec).child(el().key("body").w_full().h(s.content_h));
    match s.mode {
        Mode::TailGapIf => base.on_scroll_tail_gap_if(s.margin, |st: &mut State, far| {
            st.reports.push(far);
            let changed = st.show_jump != far;
            st.show_jump = far;
            st.rebuild_on_report && changed
        }),
        Mode::TailGap => base.on_scroll_tail_gap(s.margin, |st: &mut State, far| {
            st.reports.push(far);
            st.show_jump = far;
        }),
        Mode::FarFromBottomIf => base.on_far_from_bottom_if(s.margin, None, |st: &mut State, far| {
            st.reports.push(far);
            let changed = st.show_jump != far;
            st.show_jump = far;
            st.rebuild_on_report && changed
        }),
    }
}

fn setup(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(state, view, (200.0, 800.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    rt
}

fn scroll_above_bottom(rt: &mut Runtime<State>, gap: f32) {
    let max = (rt.state.content_h - 800.0).max(0.0);
    let target = (max - gap).max(0.0);
    rt.update_if(|_, tx| {
        tx.scroll_to_y("scroll", target);
        false
    });
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn tail_gap_if_fires_below_viewport_height_without_rebuilding_when_false() {
    let mut rt = setup(State::default());
    assert_eq!(rt.state.reports, [false], "initial report arrives once at bottom");
    let commits_after_mount = rt.stats.commits;
    assert_eq!(commits_after_mount, 1, "initial false return causes zero extra view rebuilds");

    // 100 pt and exact boundary 120 pt remain false on an 800 pt viewport.
    scroll_above_bottom(&mut rt, 100.0);
    assert_eq!(rt.state.reports, [false]);
    scroll_above_bottom(&mut rt, 120.0);
    assert_eq!(rt.state.reports, [false], "comparison is strictly greater than margin");

    // 121 pt above bottom flips true even though 121 < 800 (viewport height).
    scroll_above_bottom(&mut rt, 121.0);
    assert_eq!(rt.state.reports, [false, true]);
    assert!(rt.state.show_jump);
    assert_eq!(rt.stats.commits, commits_after_mount, "returning false suppresses view rebuilds");

    // Resting frames emit neither callbacks nor commits.
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.reports, [false, true]);
    assert_eq!(rt.stats.commits, commits_after_mount);

    // Moving back within 120 pt flips false again.
    scroll_above_bottom(&mut rt, 80.0);
    assert_eq!(rt.state.reports, [false, true, false]);
    assert!(!rt.state.show_jump);
    assert_eq!(rt.stats.commits, commits_after_mount);
}

#[test]
fn far_from_bottom_if_keeps_viewport_height_clamp() {
    let mut rt = setup(State { mode: Mode::FarFromBottomIf, margin: 120.0, ..State::default() });
    assert_eq!(rt.state.reports, [false]);

    scroll_above_bottom(&mut rt, 150.0);
    assert_eq!(rt.state.reports, [false], "150 pt is still within the 800 pt viewport height");
    scroll_above_bottom(&mut rt, 700.0);
    assert_eq!(rt.state.reports, [false], "700 pt is still within the 800 pt viewport height");
    scroll_above_bottom(&mut rt, 850.0);
    assert_eq!(rt.state.reports, [false, true], "past 800 pt flips true");
}

#[test]
fn tail_gap_unconditional_rebuilds_only_on_transitions() {
    let mut rt = setup(State { mode: Mode::TailGap, margin: 100.0, ..State::default() });
    assert_eq!(rt.state.reports, [false]);
    let commits_at_rest = rt.stats.commits;

    scroll_above_bottom(&mut rt, 50.0);
    assert_eq!(rt.state.reports, [false]);
    assert_eq!(rt.stats.commits, commits_at_rest, "no transition means no rebuild");

    scroll_above_bottom(&mut rt, 150.0);
    assert_eq!(rt.state.reports, [false, true]);
    assert_eq!(rt.stats.commits, commits_at_rest + 1, "transition triggers one rebuild");

    scroll_above_bottom(&mut rt, 300.0);
    assert_eq!(rt.state.reports, [false, true]);
    assert_eq!(rt.stats.commits, commits_at_rest + 1, "staying past margin triggers no rebuild");

    scroll_above_bottom(&mut rt, 40.0);
    assert_eq!(rt.state.reports, [false, true, false]);
    assert_eq!(rt.stats.commits, commits_at_rest + 2);
}

#[test]
fn switching_basis_between_viewport_and_fixed_reevaluates_threshold() {
    let mut rt = setup(State { mode: Mode::FarFromBottomIf, margin: 120.0, rebuild_on_report: true, ..State::default() });
    scroll_above_bottom(&mut rt, 200.0);
    assert_eq!(rt.state.reports, [false], "viewport-clamped: 200 <= 800");

    // Switch to fixed 120 pt at the same scroll offset -> immediately flips true.
    rt.update(|s, _| s.mode = Mode::TailGapIf);
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.reports, [false, true], "fixed: 200 > 120");

    // Raise fixed margin past 200 pt -> flips false again.
    rt.update(|s, _| s.margin = 250.0);
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.reports, [false, true, false], "fixed: 200 <= 250");
}

#[test]
fn non_overflowing_and_clamped_margins_stay_false_until_scrolled_up() {
    for margin in [0.0, -25.0, f32::NAN] {
        let rt = setup(State { margin, content_h: 400.0, ..State::default() });
        assert_eq!(rt.state.reports, [false], "fitting content with margin {margin:?} is never far");
    }

    let mut rt = setup(State { margin: -10.0, content_h: 1200.0, ..State::default() });
    assert_eq!(rt.state.reports, [false], "at bottom with clamped 0 margin is false");
    scroll_above_bottom(&mut rt, 1.0);
    assert_eq!(rt.state.reports, [false, true], "1 pt above bottom exceeds clamped 0 margin");
}

#[test]
fn content_growth_past_fixed_margin_while_stationary_reports_true() {
    let mut rt = setup(State {
        margin: 120.0,
        content_h: 1600.0,
        stick_bottom: false,
        ..State::default()
    });
    // Scroll to the bottom (max = 800).
    scroll_above_bottom(&mut rt, 0.0);
    assert_eq!(rt.state.reports.last(), Some(&false));
    let before = rt.state.reports.len();

    // Grow content by 200 pt while unpinned offset stays at 800 -> tail gap becomes 200 > 120.
    rt.update(|s, tx| {
        s.content_h = 1800.0;
        tx.instant();
    });
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(&rt.state.reports[before..], &[true]);
}

#[test]
fn slack_held_arms_deadline_wake_with_zero_idle_frames_and_virtual_instant_preserves_it() {
    #[derive(Default)]
    struct DockState {
        rows: usize,
        dock: f32,
    }
    fn dock_view(s: &DockState, _: &mut Cx<DockState>) -> El {
        let stack = col()
            .key("stack")
            .w_full()
            .growth({
                let mut g = crate::el::GrowthSpec::default();
                g.spring = crate::Spring::new(0.08, 0.0);
                g.edge.mask_max = 0.0;
                g.edge.floor = 0.0;
                g
            })
            .virtual_rows(
                s.rows,
                48.0,
                |_: &DockState, i| std::borrow::Cow::Owned(format!("r{i}")),
                |_: &DockState, i| el().w_full().h(if i >= 30 { 12.0 } else { 48.0 }),
            );
        col()
            .size(320.0, 400.0)
            .child(
                col()
                    .key("scroll")
                    .w_full()
                    .grow(1.0)
                    .shrink()
                    .scroll(ScrollSpec { stick_bottom: true })
                    .child(stack),
            )
            .child(el().key("dock").w_full().h(s.dock))
    }

    let mut rt = crate::runtime::Runtime::new(
        DockState { rows: 30, dock: 120.0 },
        dock_view,
        (320.0, 400.0),
        crate::runtime::Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for _ in 0..8 {
        if !rt.animating {
            break;
        }
        rt.frame(1.0 / 120.0);
    }

    // Shrink the dock by 84 pt on a fast 25 ms tween while a small 12 pt row grows in (~20 ms):
    // once both the dock resize and row growth land, ~72 pt of freed room sits in `SlackPhase::Held`
    // waiting out `SLACK_WAIT` (120 ms) with zero active scene/growth tracks.
    rt.update(|s, tx| {
        s.dock = 36.0;
        s.rows = 31;
        tx.motion_curve(rune_motion::Curve::tween(0.025, rune_motion::Easing::EASE_OUT));
    });
    let scroll_idx = rt.core().scroll_viewport("scroll").unwrap();
    let scroll_id = rt.tree.nodes[scroll_idx].id;
    let mut animating_at_hold = true;
    for _ in 0..48 {
        animating_at_hold = rt.frame(1.0 / 120.0);
        if !animating_at_hold {
            break;
        }
    }
    let held_h = rt.scroll.scrolls[&scroll_id].slack.height();
    assert!(
        held_h > 20.0 && matches!(rt.scroll.scrolls[&scroll_id].slack.phase, SlackPhase::Held { .. }),
        "expected >20 pt Held slack, got {:?}",
        rt.scroll.scrolls[&scroll_id].slack
    );
    assert!(
        !animating_at_hold && !rt.animating,
        "SlackPhase::Held must not keep continuous 120 Hz frames alive"
    );
    let wake = rt.wake_deadline().expect("SlackPhase::Held must arm a deadline wake");
    assert!(
        wake > rt.clock + 0.02 && wake <= rt.clock + SLACK_WAIT + 1e-4,
        "wake deadline {wake} should lie within (clock, clock + SLACK_WAIT] (clock={})",
        rt.clock
    );
    assert!(
        rt.paint.fast.idle_stamp.is_some(),
        "SlackPhase::Held wake must remain idle_paint_eligible"
    );
    assert!(!rt.frame(0.01));

    // Internal virtual-scroll `Commit::Instant` pass preserves active `Slack` instead of landing it.
    {
        let (core, mut app) = rt.split_mut();
        core.commit_virtual_scroll(
            &mut app,
            &crate::el::Tx { commit: crate::el::Commit::Instant, ..crate::el::Tx::default() },
        );
    }
    assert!(
        (rt.scroll.scrolls[&scroll_id].slack.height() - held_h).abs() < 0.5,
        "internal virtual-scroll instant commit must preserve active Slack ({held_h} -> {})",
        rt.scroll.scrolls[&scroll_id].slack.height()
    );

    // Crossing `wake` wakes into `SlackPhase::Closing` (`animating == true`) and glides shut.
    let wait_rem = (wake - rt.clock) + 1.0 / 120.0;
    assert!(rt.frame(wait_rem), "crossing SLACK_WAIT must start closing glide");
    assert!(matches!(rt.scroll.scrolls[&scroll_id].slack.phase, SlackPhase::Closing));
    let mut guard = 0;
    while (rt.animating || rt.wake_deadline().is_some()) && guard < 240 {
        rt.frame(1.0 / 120.0);
        guard += 1;
    }
    assert!(
        rt.scroll.scrolls[&scroll_id].slack.height().abs() < 0.05,
        "slack closed smoothly to zero: {}",
        rt.scroll.scrolls[&scroll_id].slack.height()
    );

    // Explicit user `tx.instant()` still lands `Slack` immediately.
    rt.update(|s, tx| {
        s.dock = 120.0;
        tx.settle();
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| {
        s.dock = 36.0;
        s.rows = 32;
        tx.motion_curve(rune_motion::Curve::tween(0.025, rune_motion::Easing::EASE_OUT));
    });
    for _ in 0..8 {
        rt.frame(1.0 / 120.0);
    }
    assert!(rt.scroll.scrolls[&scroll_id].slack.height() > 20.0);
    rt.update(|_, tx| {
        tx.instant();
    });
    rt.frame(1.0 / 120.0);
    assert_eq!(
        rt.scroll.scrolls[&scroll_id].slack.height(),
        0.0,
        "explicit user tx.instant() must land Slack"
    );
}
