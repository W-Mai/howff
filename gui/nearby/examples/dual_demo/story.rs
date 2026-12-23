use super::model::{GameRow, LibraryKind, NetworkPeer, Page, Phase, RoomRow, View};
use super::scene::{Frame, Pose};

pub const FPS: u32 = 25;
pub const SECONDS: f32 = 26.0;
pub const FRAMES: u32 = FPS * SECONDS as u32;

pub struct Screen {
    pub view: View,
    pub holding_x: bool,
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

// Every chapter starts on the shelf. Preserve the launcher behind both panels.
fn lobby(network: bool, found: bool) -> View {
    let mut view = View {
        return_to_launcher: true,
        lobby: true,
        page: Page::Lobby,
        refreshing: !found,
        back_label: "返回".into(),
        ..View::default()
    };
    if found {
        view.room_selected = Some(0);
        view.room_game = if network { "仅组网" } else { "魂斗罗" }.into();
        view.rooms.push(RoomRow {
            key: "demo-room".into(),
            name: "白色掌机".into(),
            detail: view.room_game.clone(),
            signal: 4,
            available: true,
        });
    }
    view
}

fn room(network: bool, host: bool, phase: Phase) -> View {
    let mut view = base();
    view.back_label = "返回".into();
    view.phase = phase;
    view.page = if host { Page::Host } else { Page::Joined };
    view.lobby = !host;
    view.ready = matches!(phase, Phase::HostReady | Phase::WaitingStart);
    view.busy = matches!(phase, Phase::Creating | Phase::Connecting | Phase::Checking);
    view.room_name = "白色掌机".into();
    if network {
        view.network_only = true;
        view.current_game = false;
        view.title.clear();
        view.core.clear();
        if phase == Phase::NetworkConnected {
            let addresses = ["192.168.49.1", "192.168.49.2"];
            view.connected = true;
            view.local_address = addresses[usize::from(!host)].into();
            view.peers.push(NetworkPeer {
                name: view.player_names[usize::from(host)].clone(),
                address: addresses[usize::from(host)].into(),
            });
        }
    }
    view
}

fn host(t: f32) -> View {
    match t {
        1.8..2.3 => {
            let mut view = home(false);
            view.busy = true;
            view.preparing_netplay = true;
            view.status = "正在准备联机".into();
            view.launcher.key.clear();
            view
        }
        2.3..3.6 | 12.0..12.8 => base(),
        3.6..4.3 => room(false, true, Phase::Creating),
        4.3..7.6 => room(false, true, Phase::WaitingPeer),
        7.6..8.5 => room(false, true, Phase::ApprovalPending),
        8.5..10.0 => room(false, true, Phase::PeerPreparing),
        10.0..12.0 => room(false, true, Phase::HostReady),
        14.0..15.4 => lobby(false, false),
        15.4..16.8 => View {
            page: Page::Mode,
            ..lobby(false, false)
        },
        16.8..18.1 => View {
            page: Page::Choice,
            status: "建立局域网连接，供游戏或应用使用。".into(),
            ..room(true, true, Phase::Idle)
        },
        18.1..18.8 => room(true, true, Phase::Creating),
        18.8..21.4 => room(true, true, Phase::WaitingPeer),
        21.4..22.3 => room(true, true, Phase::ApprovalPending),
        22.3..23.0 => room(true, true, Phase::PeerPreparing),
        23.0..25.0 => room(true, true, Phase::NetworkConnected),
        _ => home(t >= 25.0),
    }
}

fn guest(t: f32) -> View {
    match t {
        5.3..7.0 => lobby(false, t >= 6.1),
        7.0..7.6 => room(false, false, Phase::Connecting),
        7.6..8.5 => room(false, false, Phase::ApprovalPendingClient),
        8.5..9.4 => room(false, false, Phase::Checking),
        9.4..10.0 => room(false, false, Phase::Notifying),
        10.0..12.0 => room(false, false, Phase::WaitingStart),
        12.0..12.8 => lobby(false, false),
        19.1..21.0 => lobby(true, t >= 19.9),
        21.0..21.4 => room(true, false, Phase::Connecting),
        21.4..22.3 => room(true, false, Phase::ApprovalPendingClient),
        22.3..23.0 => room(true, false, Phase::Connecting),
        23.0..25.0 => room(true, false, Phase::NetworkConnected),
        _ => {
            let mut view = home(t >= 25.0);
            view.library.shelf = howff_menu::shelf::Presentation::Rack;
            view.entries.rotate_right(1);
            view.selected = 1;
            view
        }
    }
}

pub fn at(t: f32) -> Shot {
    let t = t.rem_euclid(SECONDS);
    let host_events = [
        (1.0, "X"),
        (3.6, "A"),
        (8.5, "A"),
        (12.0, "B"),
        (12.8, "B"),
        (14.0, "SELECT"),
        (15.4, "DOWN"),
        (16.8, "A"),
        (18.1, "A"),
        (22.3, "A"),
        (25.0, "B"),
    ];
    let guest_events = [
        (5.3, "SELECT"),
        (7.0, "A"),
        (12.0, "B"),
        (12.8, "B"),
        (19.1, "SELECT"),
        (21.0, "A"),
        (25.0, "B"),
    ];
    let holding_x = (1.0..1.8).contains(&t);
    let host_focus = envelope(t, 0.9, 4.5) + envelope(t, 7.5, 9.0) + envelope(t, 13.6, 18.3);
    let guest_focus = envelope(t, 4.5, 7.5) + envelope(t, 18.3, 21.3);
    let focus = host_focus - guest_focus;
    let float =
        (t * std::f32::consts::TAU / 5.0).sin() * (1.0 - smooth(t / 1.5) + envelope(t, 24.0, 25.0));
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
        (0.0, "从收藏出发", "HOWFF"),
        (1.0, "长按 X 联机", "PLAYER 1"),
        (2.8, "创建房间", "PLAYER 1   /   A"),
        (5.0, "发现好友房间", "PLAYER 2   /   SELECT"),
        (6.6, "加入房间", "PLAYER 2   /   A"),
        (7.6, "确认加入", "PLAYER 1   /   A"),
        (10.0, "双机就绪", "PLAYER 1  +  PLAYER 2"),
        (12.0, "返回收藏", "B"),
        (13.7, "打开好友房间", "PLAYER 1   /   SELECT"),
        (15.3, "向下展开仅组网", "PLAYER 1   /   DOWN"),
        (16.8, "创建组网房间", "PLAYER 1   /   A"),
        (19.0, "发现组网房间", "PLAYER 2   /   SELECT"),
        (20.6, "加入房间", "PLAYER 2   /   A"),
        (21.5, "确认加入", "PLAYER 1   /   A"),
        (23.0, "组网已完成", "WI-FI DIRECT"),
        (25.0, "保持连接", "B"),
    ];
    let (_, title, subtitle) = captions.iter().rev().find(|cue| t >= cue.0).unwrap();
    let stage = [1.0, 5.0, 7.6, 12.0, 15.3, 19.0, 23.0].partition_point(|start| *start <= t);
    Shot {
        screens: [
            Screen {
                view: host(t),
                holding_x,
                press: host_events.iter().filter(|(event, _)| t >= *event).count() as u8,
            },
            Screen {
                view: guest(t),
                holding_x: false,
                press: guest_events.iter().filter(|(event, _)| t >= *event).count() as u8,
            },
        ],
        frame: Frame {
            time: t,
            poses,
            buttons: [
                if holding_x {
                    ("X", 1.0)
                } else {
                    button(t, &host_events)
                },
                button(t, &guest_events),
            ],
            title,
            subtitle,
            stage,
            connected: (10.0..12.0).contains(&t) || t >= 23.0,
        },
    }
}
