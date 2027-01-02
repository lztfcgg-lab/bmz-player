use super::*;

fn prepend_and_return(app: &mut WinitApp, client: &mut Client) {
    // Give both folders the same title so only the original key identifies the row.
    let earlier = Definition { folder: "first".into(), ..definition() };
    assert_eq!(edit(app, client, Edit::Register(earlier)), 2);
    app.exit_folder();
    finish_select_list_load(app);
    assert!(app.select.folder_stack.is_empty());
    assert!(client.outgoing.is_empty());
}

fn expect_original_menu(app: &mut WinitApp, client: &mut Client) {
    app.enter_or_play_selected();
    finish_select_list_load(app);
    for expected in ["folder.opened", "folder.selection_changed"] {
        let event = client.event();
        assert_eq!(event.event, expected);
        assert_eq!((event.focus.folder.as_str(), event.focus.revision), ("tool", 1));
    }
    assert!(client.outgoing.is_empty());
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn key_config_returns_to_the_moved_tool_root() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        app.exit_folder();
        finish_select_list_load(&mut app);
        assert_eq!(client.event().event, "folder.closed");
        assert_eq!(app.select.selected_index, 0);
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        assert!(in_settings_stack(&app.select.folder_stack));

        prepend_and_return(&mut app, &mut client);
        expect_original_menu(&mut app, &mut client);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn key_config_returns_to_the_native_root_after_first_registration() {
    with_select_app(|mut app, _, _| {
        let mut client = app.connect_external_folders();
        app.reload_select_items();
        finish_select_list_load(&mut app);
        app.move_selection(SelectMove::First);
        let original = select_item_key(&app.select.select_items[0]);
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        assert!(in_settings_stack(&app.select.folder_stack));
        assert_eq!(edit(&mut app, &mut client, Edit::Register(definition())), 1);
        app.exit_folder();
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert_eq!(app.select.selected_index, 1);
        assert_eq!(select_item_key(&app.select.select_items[1]), original);
        assert!(client.outgoing.is_empty());

        // The same native row moves back when the connection goes away.
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        drop(client);
        app.poll_select_list();
        assert!(app.integrations.external_folders.is_none());
        app.exit_folder();
        finish_select_list_load(&mut app);
        assert_eq!(app.select.selected_index, 0);
        assert_eq!(select_item_key(&app.select.select_items[0]), original);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn a_chart_jump_out_of_browse_returns_to_the_moved_tool_root() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        let chart = app.selected_chart_row().unwrap().chart.as_ref().unwrap();
        let target = ChartJumpTarget::Hash(chart.sha256);
        let folder = chart.folder_path.clone();
        assert!(app.select_registered_chart(&folder, target));
        finish_select_list_load(&mut app);
        assert!(app.chart_jump_complete(target));
        assert_eq!(client.event().event, "folder.closed");

        prepend_and_return(&mut app, &mut client);
        expect_original_menu(&mut app, &mut client);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn a_folder_registration_cannot_refilter_a_chart_jump() {
    use crate::app::SelectDifficultyFilter;
    use crate::app::start_control::Outcome;

    with_select_app(|mut app, _, path| {
        let directory = path.parent().unwrap();
        for (name, level) in [("Normal", 2), ("Another", 4)] {
            std::fs::write(
                directory.join(format!("{name}.bms")),
                format!("#TITLE {name}\n#BPM 120\n#DIFFICULTY {level}\n#00111:01\n"),
            )
            .unwrap();
        }
        let boot = &mut app.boot;
        crate::storage::scan::scan_song_roots(
            &mut boot.library_db,
            &boot.app_config.songs.roots,
            &boot.app_config.scan,
            2,
            false,
        )
        .unwrap();
        let id = boot.library_db.chart_id_by_title("Another").unwrap().unwrap();
        let hash = boot.library_db.chart_sha256_by_chart_id(id).unwrap().unwrap();
        let target = ChartJumpTarget::Verified { chart_id: id, sha256: hash };
        let (events, _rx) = crate::app::playback::channel();
        app.integrations.playback = Some(events);
        app.select.select_difficulty_filter = SelectDifficultyFilter::Normal;
        app.reload_select_items();
        finish_select_list_load(&mut app);
        let mut client = app.connect_external_folders();
        assert_eq!(edit(&mut app, &mut client, Edit::Register(definition())), 1);
        // Do not poll the root refresh until the jump has superseded it.
        assert!(app.select.list_loader.loading());
        let mut pending = app.wait_for_test_chart_jump(hash);
        finish_select_list_load(&mut app);
        app.poll_play_control();
        assert_eq!(pending.try_recv().unwrap(), Outcome::Selected);
        assert!(app.chart_jump_complete(target));

        // A deferred refresh would reapply NORMAL on the next frame and hide ANOTHER.
        app.poll_select_list();
        finish_select_list_load(&mut app);
        assert!(app.chart_jump_complete(target));
        assert_eq!(app.select.select_difficulty_filter, SelectDifficultyFilter::Normal);

        // A real library refresh still applies the user's filter.
        app.reload_select_items();
        finish_select_list_load(&mut app);
        assert!(!app.chart_jump_complete(target));
        app.exit_folder();
        finish_select_list_load(&mut app);
        assert_eq!(app.select.select_items[0].display_name(), "練習");
    });
}
