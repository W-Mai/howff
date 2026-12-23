use super::*;
use crate::launcher::confirmation::Snapshot;
use crate::model::{Action, MenuAction, NetworkPeer};
use howff_menu::management::{Device, Entry, Package, Update};
use howff_menu::saves::{Kind, Tab};
use mirui::ui::{Parent, Style};

#[derive(Clone, Copy, Debug)]
enum Case {
    Load,
    Restore,
    Delete,
    Fresh,
    Failure,
    Settings,
    Friend,
    Home,
    Update,
    Network,
    Power,
}

impl Case {
    const ALL: [Self; 11] = [
        Self::Load,
        Self::Restore,
        Self::Delete,
        Self::Fresh,
        Self::Failure,
        Self::Settings,
        Self::Friend,
        Self::Home,
        Self::Update,
        Self::Network,
        Self::Power,
    ];

    fn expected(self) -> (&'static str, &'static str) {
        match self {
            Self::Load => ("载入存档", "自动存档"),
            Self::Restore => ("恢复备份", "槽位 1"),
            Self::Delete => ("删除存档", "自动存档"),
            Self::Fresh => ("从头开始", "超级炸弹人5"),
            Self::Failure => ("载入失败", "自动存档"),
            Self::Settings => ("保存修改", "超级炸弹人5"),
            Self::Friend => ("移除好友", "紫色掌机"),
            Self::Home => ("设为开机首页", "Howff"),
            Self::Update => ("安装更新", "Howff 0.18.0"),
            Self::Network => ("断开直连", "紫色掌机"),
            Self::Power => ("关机", ""),
        }
    }

    fn setup(self) -> View {
        let mut current = view(Page::Games);
        current.launcher.enabled = true;
        match self {
            Self::Load | Self::Restore | Self::Delete | Self::Fresh | Self::Failure => {
                let mut saves = crate::launcher::saves::tests::fixture();
                let records = &mut saves.document.as_mut().unwrap().records;
                records[0].slot = Some(-1);
                records[0].title = "自动存档".into();
                if matches!(self, Self::Restore) {
                    let mut backup = records[1].clone();
                    backup.kind = Kind::Backup;
                    backup.key = "backup1".into();
                    saves.return_key = backup.key.clone();
                    saves.return_tab = Tab::Backups;
                    records.push(backup);
                }
                current.launcher.overlay = "存档".into();
                current.launcher.overlay_kind = "saves".into();
                current.launcher.saves = Some(saves);
            }
            Self::Settings => {
                current.launcher.overlay = "游戏设置".into();
                current.launcher.overlay_kind = "configuration".into();
                current.launcher.configuration =
                    Some(crate::launcher::configuration::tests::fixture());
            }
            Self::Friend | Self::Home | Self::Update => {
                current.launcher.overlay = "应用".into();
                current.launcher.overlay_kind = "management".into();
                current.launcher.management = Some(howff_menu::management::View {
                    epoch: 2,
                    revision: 1,
                    entry: if matches!(self, Self::Friend) {
                        Entry::Device
                    } else {
                        Entry::Application
                    },
                    version: "0.17.0".into(),
                    friends: vec![Device {
                        name: "紫色掌机".into(),
                        id: "a".repeat(64),
                        ..Default::default()
                    }],
                    ..Default::default()
                });
            }
            Self::Power => {
                current.launcher.overlay = "电源".into();
                current.launcher.overlay_kind = "power".into();
                current.launcher.items = vec![
                    howff_menu::MenuItem::available(MenuAction::Back, "返回"),
                    howff_menu::MenuItem::available(MenuAction::Poweroff, "关机"),
                    howff_menu::MenuItem::available(MenuAction::Reboot, "重启"),
                ];
                current.launcher.selected = 1;
                current.launcher.confirmation = Some(howff_menu::MenuConfirmation {
                    kind: howff_menu::ConfirmationKind::Power,
                    title: "关机".into(),
                    items: vec![
                        howff_menu::MenuItem::available(MenuAction::Back, "返回"),
                        howff_menu::MenuItem::available(MenuAction::Poweroff, "确认关机"),
                    ],
                    selected: 0,
                });
            }
            Self::Network => {
                current = view(Page::Joined);
                current.network_only = true;
                current.phase = Phase::NetworkConnected;
                current.disconnect_confirmation = Some(0);
                current.peers = vec![NetworkPeer {
                    name: "紫色掌机".into(),
                    address: "192.168.49.1".into(),
                }];
                current.selected = 0;
            }
        }
        current
    }

    fn open(self, app: &mut TestApp, scene: &mut Scene, current: &mut View) {
        let launcher = scene.state.launcher();
        match self {
            Self::Load | Self::Restore => launcher.saves_input(Action::Confirm),
            Self::Delete | Self::Fresh => {
                let wanted = if matches!(self, Self::Delete) {
                    "删除存档"
                } else {
                    "从头开始"
                };
                launcher.saves_input(Action::Refresh);
                paint_at(app, scene, 980);
                let saves = launcher.saves();
                let item = (0..saves.dialog_count())
                    .find(|index| saves.dialog_row(*index) == wanted)
                    .unwrap();
                for _ in 0..item {
                    launcher.saves_input(Action::Down);
                }
                launcher.saves_input(Action::Confirm);
            }
            Self::Failure => {
                current.launcher.saves.as_mut().unwrap().error =
                    "存档文件已变化。重新读取后选择存档。".into();
                update(scene, current).unwrap();
            }
            Self::Settings => {
                for action in [Action::Confirm, Action::Right, Action::Auxiliary] {
                    launcher.configuration_input(action);
                }
            }
            Self::Friend => {
                for action in [Action::Down, Action::Confirm, Action::Confirm] {
                    launcher.management_input(action);
                }
            }
            Self::Home => {
                for action in [
                    Action::Down,
                    Action::Confirm,
                    Action::Down,
                    Action::Confirm,
                    Action::Down,
                    Action::Confirm,
                ] {
                    launcher.management_input(action);
                }
            }
            Self::Update => {
                for action in [Action::Down, Action::Down, Action::Down, Action::Confirm] {
                    launcher.management_input(action);
                }
                let management = current.launcher.management.as_mut().unwrap();
                management.revision += 1;
                management.packages = vec![Package {
                    key: "/roms/howff.tar.gz".into(),
                    name: "howff.tar.gz".into(),
                    ..Default::default()
                }];
                update(scene, current).unwrap();
                launcher.management_input(Action::Confirm);
                let management = current.launcher.management.as_mut().unwrap();
                management.revision += 1;
                management.update = Some(Update {
                    version: "0.18.0".into(),
                    digest: "a".repeat(64),
                    compatible: true,
                    ..Default::default()
                });
                update(scene, current).unwrap();
                launcher.management_input(Action::Confirm);
            }
            Self::Network | Self::Power => (),
        }
    }
}

#[test]
fn preview_confirmation_routes_use_the_same_hierarchy_and_keep_text_inside() {
    for size in [[480, 320], [640, 480]] {
        for palette in crate::theme::Palette::ALL {
            for case in Case::ALL {
                let mut app = app(size);
                app.set_theme(palette.theme()).unwrap();
                let mut current = case.setup();
                let mut scene = draw(&mut app, &current).unwrap();
                paint_at(&mut app, &scene, 530);
                case.open(&mut app, &mut scene, &mut current);
                paint_at(&mut app, &scene, 1510);
                let modal = if matches!(case, Case::Network) {
                    scene.state.network_confirmation()
                } else {
                    scene.state.launcher().confirmation()
                };
                let Snapshot {
                    copy,
                    actions,
                    selected,
                    ..
                } = modal
                    .snapshot()
                    .unwrap_or_else(|| panic!("{case:?} missing confirmation"));
                let (title, subject) = case.expected();
                assert_eq!(copy.title, title, "{case:?}");
                assert_eq!(copy.item, subject, "{case:?}");
                assert_eq!(
                    actions.len(),
                    if matches!(case, Case::Settings) { 3 } else { 2 }
                );
                if copy.danger {
                    assert_eq!(actions[selected], "返回", "{case:?}");
                }
                let root = app.world.find_by_id("confirmation-card").unwrap();
                let card = app.world.get::<ComputedRect>(root).unwrap().0;
                let body = app.world.find_by_id("confirmation-body").unwrap();
                let content = app.world.get::<ComputedRect>(body).unwrap().0;
                assert!(
                    card.w > Fixed::from_int(250) && card.h > Fixed::from_int(100),
                    "{size:?} {case:?} {card:?}"
                );

                let text_size = |label: &str, action: bool| {
                    app.world
                        .query::<Text>()
                        .iter()
                        .find_map(|(entity, text)| {
                            let button = app
                                .world
                                .get::<Parent>(entity)
                                .and_then(|parent| {
                                    app.world.get::<dialog::ConfirmationAction>(parent.0)
                                })
                                .is_some_and(|tag| tag.0);
                            if button != action
                                || text.resolve(None) != label
                                || mirui::ui::branch::is_effectively_hidden(&app.world, entity)
                                || !selection::contains(root, entity, |entity| {
                                    app.world.get::<Parent>(entity).map(|p| p.0)
                                })
                            {
                                return None;
                            }
                            let bounds = app.world.get::<ComputedRect>(entity)?.0;
                            if [copy.item.as_str(), copy.detail.as_str(), copy.time.as_str(), copy.impact.as_str(), copy.note.as_str()].contains(&label)
                                && !action {
                                let is_timestamp = label == copy.time;
                                assert!(content.y <= bounds.y && bounds.y + bounds.h <= content.y + content.h,
                                    "{size:?} {case:?} {label} outside body {content:?}: {bounds:?} timestamp={is_timestamp}");
                            }
                            if action {
                                assert!(content.y + content.h <= bounds.y, "{size:?} {case:?} {label} overlaps body");
                            }
                            assert!(
                                card.x <= bounds.x
                                    && bounds.x + bounds.w <= card.x + card.w
                                    && card.y <= bounds.y
                                    && bounds.y + bounds.h <= card.y + card.h,
                                "{size:?} {case:?} {label} {bounds:?}"
                            );
                            match app.world.get::<Style>(entity)?.font_size { mirui::ui::FontSize::Pixels(size) => Some(size), _ => None }
                        })
                        .unwrap_or_else(|| panic!("{case:?} missing visible text {label}"))
                };
                assert_eq!(text_size(title, false), style::TITLE_SIZE);
                if !subject.is_empty() {
                    assert_eq!(text_size(subject, false), 20);
                }
                assert_eq!(text_size(&copy.impact, false), 16);
                for item in [&copy.detail, &copy.time, &copy.note]
                    .into_iter()
                    .filter(|item| !item.is_empty())
                {
                    assert_eq!(text_size(item, false), 14);
                }
                let expected_border = app.theme().resolve(style::ACCENT);
                let framebuffer = app.backend.framebuffer();
                let pixels = framebuffer.read_pixels().unwrap();
                let mut buttons = app
                    .world
                    .query::<dialog::ConfirmationAction>()
                    .iter()
                    .filter(|(entity, tag)| {
                        tag.0
                            && selection::contains(root, *entity, |node| {
                                app.world.get::<Parent>(node).map(|p| p.0)
                            })
                    })
                    .map(|(entity, _)| app.world.get::<ComputedRect>(entity).unwrap().0)
                    .collect::<Vec<_>>();
                buttons.sort_by_key(|button| button.x);
                for button in &buttons {
                    assert!(
                        card.y + card.h >= button.y + button.h + Fixed::from_int(10),
                        "{size:?} {case:?}: button has no bottom padding {button:?} in {card:?}"
                    );
                }
                let focus = buttons[selected];
                assert_eq!(
                    pixels.get_pixel(
                        (focus.x + focus.w / 2).to_int(),
                        (focus.y + focus.h).to_int() - 2
                    ),
                    expected_border,
                    "{size:?} {case:?}: focused button border was clipped"
                );
                for action in actions {
                    assert_eq!(text_size(&action, true), 18);
                }
                capture_text_audit(
                    &mut app,
                    &format!("confirm-{case:?}-{}", palette.id()),
                    size,
                );
            }
        }
    }
}
