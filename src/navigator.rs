use std::path::PathBuf;
use std::time::Duration;

use bevy::prelude::*;

use crate::AppState;
use crate::config::AppSettings;
use crate::egui_ui::HudState;
use crate::emulator::Emulator;
use crate::frontend::EmuView;
use crate::jobs::Job;
use crate::loading::LoadFile;
use crate::playlists::{FAVORITES, Playlists};
use crate::ui::{FuzzyListSelect, HudLocation, SetHudText, ShowFuzzyList};
use ::navigator::{OpenStep, PLAYLIST_MENU, PLAYLIST_ROOT_MENU, ShowList, setup_navigator};
use retro_ui::TitleClick;
use retro_ui::fuzzy_list::SortOrder;

/// The shared navigator, as a resource.
#[derive(Resource, Deref, DerefMut)]
pub(crate) struct Navigator(::navigator::Navigator);

fn write_list(list: ShowList, lw: &mut MessageWriter<ShowFuzzyList>) {
    lw.write(ShowFuzzyList {
        id: list.id,
        source: list.source,
        prompt: Some(list.prompt),
        selected: list.selected,
        title: list.title,
        title_select: list.title_select,
        keep_open: true,
    });
}

impl Navigator {
    pub(crate) fn new() -> Self {
        Self(::navigator::Navigator::new())
    }

    pub(crate) fn show(&mut self, lw: &mut MessageWriter<ShowFuzzyList>) {
        if let Some(list) = self.take_show() {
            write_list(list, lw);
        }
    }

    pub(crate) fn open(&mut self, lw: &mut MessageWriter<ShowFuzzyList>) {
        if let Some(list) = self.current() {
            write_list(list, lw);
        }
    }

    fn remember_hud(&mut self, hud: &HudState) {
        let id = self.stack[self.pos as usize].id;
        if let Some(query) = hud.list_query(id) {
            let selected = hud.list_selected_item(id);
            self.remember_state(query, selected);
        }
    }
}

/// An Open... waiting for its download, and where it goes on from.
#[derive(Resource, Default)]
struct PendingOpen(Option<(Vec<String>, Job<PathBuf>)>);

/// Go to `path`, or start what is there, through [`::navigator::Navigator::open`].
fn open(
    path: Vec<String>,
    navigator: &mut Navigator,
    pending: &mut PendingOpen,
    hud: &mut HudState,
    list_writer: &mut MessageWriter<ShowFuzzyList>,
    load_writer: &mut MessageWriter<LoadFile>,
) {
    match navigator.0.open(path.clone()) {
        OpenStep::Shown => navigator.show(list_writer),
        OpenStep::Fetch(url) => {
            let job = Job::spawn(url, move |progress| {
                crate::fetch::fetch_url_with_progress(url, &|done, total| {
                    progress.set_done(done);
                    progress.set_total(total.unwrap_or(0));
                })
            });
            pending.0 = Some((path, job));
        }
        OpenStep::Launch(emu_file) => {
            hud.close_list();
            load_writer.write(LoadFile {
                emu_file,
                target_emulator: None,
                choose: false,
            });
        }
        OpenStep::Nothing => {}
    }
}

fn poll_open(
    mut pending: ResMut<PendingOpen>,
    mut navigator: ResMut<Navigator>,
    mut hud: ResMut<HudState>,
    mut list_writer: MessageWriter<ShowFuzzyList>,
    mut load_writer: MessageWriter<LoadFile>,
    mut hud_writer: MessageWriter<SetHudText>,
) {
    let Some(result) = pending.0.as_mut().and_then(|(_, job)| job.poll()) else {
        return;
    };
    let Some((path, _)) = pending.0.take() else {
        return;
    };
    match result {
        Ok(_) => open(
            path,
            &mut navigator,
            &mut pending,
            &mut hud,
            &mut list_writer,
            &mut load_writer,
        ),
        Err(e) => {
            error!("{e:#}");
            hud_writer.write(SetHudText {
                text: format!("{e:#}"),
                delay: Duration::ZERO,
                duration: Duration::from_secs(4),
                location: HudLocation::Error,
            });
        }
    }
}

fn setup_navigator_bevy(
    settings: Res<AppSettings>,
    playlists: Res<Playlists>,
    mut navigator: ResMut<Navigator>,
) -> Result<()> {
    setup_navigator(&settings.files, &mut navigator, ::newsys::system_dir())?;
    navigator.add_local(&::database::playlists::local_dir());
    for list in &playlists.lists {
        navigator.add_playlist(&list.name, list.files);
    }
    navigator.go_root();
    Ok(())
}

fn update_navigator(
    input: Res<ButtonInput<KeyCode>>,
    mut navigator: ResMut<Navigator>,
    mut list_writer: MessageWriter<ShowFuzzyList>,
    mut hud: ResMut<HudState>,
) {
    navigator.remember_hud(&hud);
    let id = navigator.stack[navigator.pos as usize].id;
    if hud.list_query(id).is_none() {
        return;
    }
    if let Some(click) = hud.take_title_click() {
        match click {
            TitleClick::Depth(depth) => navigator.to_depth(depth),
            TitleClick::Back => navigator.back(),
            TitleClick::Forward => navigator.forward(),
            TitleClick::Settings => return,
        };
        navigator.show(&mut list_writer);
    } else if input.just_pressed(KeyCode::ArrowLeft) {
        navigator.back();
        navigator.show(&mut list_writer);
    } else if input.just_pressed(KeyCode::ArrowRight) {
        navigator.forward();
        navigator.show(&mut list_writer);
    } else if input.just_pressed(KeyCode::F11) {
        if navigator.pos > 0 {
            navigator.pop();
        }
        //navigator.get_selected();
    }
}

fn handle_selection(
    mut navigator: ResMut<Navigator>,
    mut reader: MessageReader<FuzzyListSelect>,
    mut load_writer: MessageWriter<LoadFile>,
    mut list_writer: MessageWriter<ShowFuzzyList>,
    mut settings: ResMut<AppSettings>,
    mut playlists: ResMut<Playlists>,
    mut hud: ResMut<HudState>,
    mut pending: ResMut<PendingOpen>,
) {
    let current = &navigator.stack[navigator.pos as usize];
    let id = current.id;
    let path = current.path.clone();
    for msg in reader.read() {
        if msg.id == id && id == PLAYLIST_ROOT_MENU {
            let name = path.join("/");
            if let Some(index) = playlists.find(&name)
                && playlists.delete(index)
            {
                navigator.remove_playlist(&name);
            }
            navigator.pop();
            navigator.show(&mut list_writer);
        } else if msg.id == id && id == PLAYLIST_MENU {
            let [list, file_id] = path.as_slice() else {
                continue;
            };
            if msg.item == 0 {
                let file = file_id
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| navigator.files.get(list.as_str())?.get(i));
                if let (Some(file), Some(index)) = (file, playlists.find(list)) {
                    playlists.toggle(index, file, "");
                    navigator.add_playlist(list, playlists.lists[index].files);
                }
                navigator.back();
                navigator.show(&mut list_writer);
            } else {
                open(
                    path.clone(),
                    &mut navigator,
                    &mut pending,
                    &mut hud,
                    &mut list_writer,
                    &mut load_writer,
                );
            }
        } else if msg.id == id {
            debug!("Selected {:?}", msg);
            if let Some(emu_file) = msg.emu_file.clone() {
                if msg.alt && path.len() == 1 && navigator.playlists.contains(&path[0]) {
                    navigator.open_playlist_menu(msg.item);
                    navigator.show(&mut list_writer);
                    continue;
                }
                if msg.alt && path.last().is_none_or(|p| p != "dls") {
                    let mut path = path.clone();
                    path.push(msg.item.to_string());
                    open(
                        path,
                        &mut navigator,
                        &mut pending,
                        &mut hud,
                        &mut list_writer,
                        &mut load_writer,
                    );
                    continue;
                }
                if let Some(file_index) = navigator.launch(msg.item) {
                    settings.current_game = file_index as isize;
                }
                hud.close_list();
                load_writer.write(LoadFile {
                    emu_file,
                    target_emulator: None,
                    choose: msg.alt,
                });
            } else if msg.alt
                && path.is_empty()
                && msg.text != FAVORITES
                && navigator.playlists.contains(&msg.text)
            {
                navigator.open_playlist_root_menu(&msg.text);
                navigator.show(&mut list_writer);
            } else {
                let mut path = path.clone();
                path.push(msg.text.clone());
                open(
                    path,
                    &mut navigator,
                    &mut pending,
                    &mut hud,
                    &mut list_writer,
                    &mut load_writer,
                );
            }
        }
    }
}

/// The picker's order drop-down. Shuffling also stops the running demo and
/// plays the list's first entry.
fn order_list(
    mut hud: ResMut<HudState>,
    mut navigator: ResMut<Navigator>,
    mut settings: ResMut<AppSettings>,
    mut emus: Query<(&EmuView, &mut Emulator)>,
    mut load_writer: MessageWriter<LoadFile>,
    mut list_writer: MessageWriter<ShowFuzzyList>,
) {
    let Some(order) = hud.take_order_click() else {
        return;
    };
    if order != SortOrder::Shuffle {
        navigator.remember_hud(&hud);
        navigator.sort(order);
        navigator.open(&mut list_writer);
        return;
    }
    // Before shuffling, which can stall this thread.
    for (view, mut emu) in &mut emus {
        if view.index == settings.current_emu {
            emu.stop();
        }
    }
    let Some((emu_file, file_index)) = navigator.shuffle() else {
        return;
    };
    if let Some(file_index) = file_index {
        settings.current_game = file_index as isize;
    }
    hud.close_list();
    load_writer.write(LoadFile {
        emu_file,
        target_emulator: None,
        choose: false,
    });
}

/// When `--select` is passed, open the file-open selector once we start running.
fn open_select_menu(
    args: Res<crate::Args>,
    mut navigator: ResMut<Navigator>,
    mut writer: MessageWriter<ShowFuzzyList>,
) {
    if args.select {
        navigator.show(&mut writer);
    }
}

pub struct NavigatorPlugin;

impl Plugin for NavigatorPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Navigator::new())
            .init_resource::<PendingOpen>()
            .add_systems(Startup, setup_navigator_bevy)
            .add_systems(OnEnter(AppState::Running), open_select_menu)
            .add_systems(
                Update,
                (
                    update_navigator,
                    order_list,
                    poll_open,
                    handle_selection.run_if(on_message::<FuzzyListSelect>),
                ),
            );
    }
}
