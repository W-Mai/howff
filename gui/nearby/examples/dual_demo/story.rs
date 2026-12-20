use super::model::{GameRow, LibraryKind, NetworkPeer, Page, Phase, RoomRow, View};
use super::scene::{Frame, Pose};
use super::theme::Palette;

pub const FPS: u32 = 25;
pub const SECONDS: f32 = 20.0;
pub const FRAMES: u32 = FPS * SECONDS as u32;

pub struct Screen {
    pub view: View,
    pub palette: Palette,
    pub press: u8,
}

pub struct Shot {
    pub screens: [Screen; 2],
    pub frame: Frame,
}

fn base() -> View {
    View {
        title: "魂斗罗".into(),
        core: "NES / FC".into(),
        return_to_launcher: true,
        current_game: true,
        player_names: ["白色掌机".into(), "紫色掌机".into()],
        ..View::default()
    }
}

fn home(retained: bool) -> View {
    let mut view = View {
        page: Page::Games,
        ..View::default()
    };
    view.launcher.enabled = true;
    view.launcher.retained = retained;
    view.launcher.key = "contra".into();
    view.launcher.netplay = true;
    view.library.kind = LibraryKind::Favorites;
    view.library.position = 1;
    view.entries = [
        ("contra", "魂斗罗", "nes"),
        ("bomberman", "超级炸弹人 5", "snes"),
        ("tetris", "俄罗斯方块", "gb"),
        ("fire-emblem", "火焰纹章", "gba"),
    ]
    .into_iter()
    .map(|(key, name, icon)| GameRow {
        key: key.into(),
        name: name.into(),
        icon: icon.into(),
        favorite: true,
        ..GameRow::default()
    })
    .collect();
    view.library.total = view.entries.len();
    view
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn envelope(t: f32, begin: f32, end: f32) -> f32 {
    smooth((t - begin) / 0.75) * (1.0 - smooth((t - end) / 0.75))
}

fn button(t: f32, events: &[(f32, &'static str)]) -> (&'static str, f32) {
    events
        .iter()
        .rev()
        .find_map(|(event, key)| {
            let age = t - event;
            (0.0..0.48)
                .contains(&age)
                .then(|| (*key, (1.0 - age / 0.48).powi(2)))
        })
        .unwrap_or(("", 0.0))
}

pub fn at(t: f32) -> Shot {
    let t = t.rem_euclid(SECONDS);
    let mut left = if (1.0..12.6).contains(&t) {
        base()
    } else {
        home((15.5..18.0).contains(&t))
    };
    let mut right = if (5.3..12.6).contains(&t) {
        base()
    } else {
        home((15.5..18.0).contains(&t))
    };
    let stage = match t {
        t if t < 2.0 => 0,
        t if t < 4.8 => 1,
        t if t < 7.6 => 2,
        t if t < 10.0 => 3,
        t if t < 12.6 => 4,
        t if t < 15.5 => 5,
        t if t < 18.0 => 6,
        _ => 0,
    };
    if (2.6..12.6).contains(&t) {
        left.page = Page::Host;
        left.phase = if t < 3.3 {
            Phase::Creating
        } else {
            Phase::WaitingPeer
        };
        left.busy = t < 3.3;
        if t >= 3.3 {
            left.room_name = "房间 A216".into();
        }
    }
    if (5.3..7.0).contains(&t) {
        right.page = Page::Lobby;
        right.lobby = true;
        right.current_game = false;
        right.title.clear();
        right.core.clear();
        right.refreshing = t < 6.5;
        if t >= 5.9 {
            right.rooms.push(RoomRow {
                key: "demo-room".into(),
                name: "房间 A216".into(),
                detail: "魂斗罗".into(),
                signal: 4,
                available: true,
            });
            right.status = "已发现附近房间".into();
        }
    }
    if (7.0..12.6).contains(&t) {
        right.page = Page::Joined;
        right.room_name = "房间 A216".into();
        right.selected = 0;
        right.phase = match t {
            t if t < 7.6 => Phase::Connecting,
            t if t < 8.5 => Phase::ApprovalPendingClient,
            t if t < 9.4 => Phase::Checking,
            t if t < 10.0 => Phase::Notifying,
            _ => Phase::WaitingStart,
        };
        left.phase = match t {
            t if t < 7.6 => Phase::WaitingPeer,
            t if t < 8.5 => Phase::ApprovalPending,
            t if t < 10.0 => Phase::PeerPreparing,
            _ => Phase::HostReady,
        };
        left.ready = t >= 10.0;
        right.ready = t >= 10.0;
        right.busy = t < 10.0;
    }
    if (12.6..15.5).contains(&t) {
        for (index, view) in [&mut left, &mut right].into_iter().enumerate() {
            *view = base();
            view.network_only = true;
            view.current_game = false;
            view.title.clear();
            view.core.clear();
            view.selected = 0;
            view.page = if t < 13.5 {
                Page::Mode
            } else if index == 0 {
                Page::Host
            } else {
                Page::Joined
            };
            if t >= 13.5 {
                view.phase = Phase::NetworkConnected;
                view.connected = true;
                view.room_name = "房间 A216".into();
                view.local_address = if index == 0 {
                    "192.168.49.1"
                } else {
                    "192.168.49.2"
                }
                .into();
                view.peers.push(NetworkPeer {
                    name: view.player_names[1 - index].clone(),
                    address: if index == 0 {
                        "192.168.49.2"
                    } else {
                        "192.168.49.1"
                    }
                    .into(),
                });
            }
        }
    }
    let palette = if (16.2..17.0).contains(&t) {
        Palette::Sunset
    } else if (17.0..18.0).contains(&t) {
        Palette::Night
    } else {
        Palette::Forest
    };
    if (15.5..18.0).contains(&t) {
        left.selected = usize::from(t >= 16.0);
        right.selected = 1 - left.selected;
        for view in [&mut left, &mut right] {
            view.library.position = view.selected + 1;
            view.launcher.key = view.entries[view.selected].key.clone();
        }
    }
    let host_events = [
        (0.95, "X"),
        (2.55, "A"),
        (8.45, "A"),
        (13.45, "A"),
        (16.2, "Y"),
        (17.0, "Y"),
        (18.0, "Y"),
    ];
    let guest_events = [
        (5.25, "SELECT"),
        (6.95, "A"),
        (13.45, "A"),
        (16.2, "Y"),
        (17.0, "Y"),
        (18.0, "Y"),
    ];
    let host_focus = envelope(t, 1.5, 4.5) + envelope(t, 7.5, 9.0);
    let guest_focus = envelope(t, 4.5, 7.5);
    let focus = host_focus - guest_focus;
    let float =
        (t * std::f32::consts::TAU / 5.0).sin() * (1.0 - smooth(t / 1.5) + envelope(t, 18.0, 19.0));
    let poses = [
        Pose {
            x: 300.0 + 28.0 * focus,
            y: 440.0 + 5.0 * float - 28.0 * host_focus,
            scale: 0.93 + 0.18 * host_focus - 0.18 * guest_focus,
            angle: -5.0 + 7.0 * host_focus - 3.0 * guest_focus + float,
        },
        Pose {
            x: 820.0 + 28.0 * focus,
            y: 440.0 - 5.0 * float - 28.0 * guest_focus,
            scale: 0.93 + 0.18 * guest_focus - 0.18 * host_focus,
            angle: 5.0 - 7.0 * guest_focus + 3.0 * host_focus - float,
        },
    ];
    let captions = [
        ("从收藏出发", howff_menu::brand::NAME),
        ("创建房间", "PLAYER 1"),
        ("发现附近的房间", "PLAYER 2"),
        ("确认加入", "PLAYER 1"),
        ("双机就绪", "PLAYER 1  +  PLAYER 2"),
        ("仅组网", "WI-FI DIRECT"),
        ("主题切换", "LIGHT  /  WARM  /  DARK"),
    ];
    Shot {
        screens: [
            Screen {
                view: left,
                palette,
                press: host_events.iter().filter(|(event, _)| t >= *event).count() as u8,
            },
            Screen {
                view: right,
                palette,
                press: guest_events.iter().filter(|(event, _)| t >= *event).count() as u8,
            },
        ],
        frame: Frame {
            time: t,
            poses,
            buttons: [button(t, &host_events), button(t, &guest_events)],
            title: captions[stage].0,
            subtitle: captions[stage].1,
            stage,
            connected: (10.0..15.5).contains(&t),
        },
    }
}
