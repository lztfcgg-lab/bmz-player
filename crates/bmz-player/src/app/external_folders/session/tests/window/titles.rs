use super::*;

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn screenshot_folder_tracks_the_displayed_menu_and_browse_titles() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        assert_eq!(app.select_snapshot().current_folder, "練習");

        app.enter_or_play_selected();
        finish_select_list_load(&mut app);
        assert_eq!(app.select_snapshot().current_folder, "Select");

        let mut renamed = definition();
        renamed.title = "Training".into();
        renamed.items[0].title = Some("Choose a song".into());
        assert_eq!(edit(&mut app, &mut client, Edit::Update(renamed)), 2);
        let snapshot = app.select_snapshot();
        assert_eq!(snapshot.current_folder, "Choose a song");
        assert_eq!(snapshot.directory, "Training > Choose a song > ");

        app.exit_folder();
        finish_select_list_load(&mut app);
        assert_eq!(app.select_snapshot().current_folder, "Training");
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removal_during_search_closes_the_last_rendered_browse_revision() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        app.set_search_mode(true);
        app.paste_select_search("Original");
        let mut update = definition();
        update.title = "Training".into();
        update.items[0].title = Some("Choose".into());
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        assert!(app.select_snapshot().directory.starts_with("Training > Choose > "));
        app.render_current_scene(None);
        assert!(client.outgoing.is_empty());

        // A further edit was accepted but never reached the screen.
        assert_eq!(edit(&mut app, &mut client, Edit::Update(definition())), 3);
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 4);
        let closed = client.event();
        assert_eq!(closed.event, "folder.closed");
        assert_eq!((closed.focus.item.as_str(), closed.focus.revision), ("pick", 2));
        finish_select_list_load(&mut app);
        assert!(client.outgoing.is_empty());
    });
}

fn update_parent_and_return(app: &mut WinitApp, client: &mut Client) {
    let before = app.select_snapshot().directory;
    let child = before.strip_prefix("練習 > ").unwrap();
    assert!(!child.is_empty());
    let mut update = definition();
    update.title = "Training".into();
    update.items.swap(0, 1);
    assert_eq!(edit(app, client, Edit::Update(update)), 2);
    assert!(!app.select.list_loader.loading());
    assert_eq!(app.select_snapshot().directory, format!("Training > {child}"));
    app.render_current_scene(None);
    assert!(client.outgoing.is_empty());

    app.exit_folder();
    finish_select_list_load(app);
    assert_eq!(app.select_snapshot().directory, "Training > ");
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn key_config_tracks_the_menu_title_and_returns_to_the_moved_item() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        assert!(in_settings_stack(&app.select.folder_stack));

        update_parent_and_return(&mut app, &mut client);
        assert_eq!(app.select.selected_index, 1);
        let event = client.event();
        assert_eq!(event.event, "folder.selection_changed");
        assert_eq!((event.focus.item.as_str(), event.focus.revision), ("pick", 2));
        app.render_current_scene(None);
        app.enter_or_play_selected();
        finish_select_list_load(&mut app);
        assert!(in_picker(&app.select.folder_stack));
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn search_results_track_the_menu_title_and_return_to_the_moved_item() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        app.move_selection(SelectMove::Next);
        app.poll_select_list();
        assert_eq!(client.event().focus.item, "reset");
        app.set_search_mode(true);
        app.paste_select_search("Original");
        app.execute_song_search();
        finish_select_list_load(&mut app);
        assert_eq!(parse_search_query(&app.select.folder_stack[1]), Some("Original"));
        assert_eq!(client.event().event, "folder.closed");

        update_parent_and_return(&mut app, &mut client);
        assert_eq!(app.select.selected_index, 0);
        for expected in ["folder.opened", "folder.selection_changed"] {
            let event = client.event();
            assert_eq!(event.event, expected);
            assert_eq!((event.focus.item.as_str(), event.focus.revision), ("reset", 2));
        }
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn key_config_inside_browse_tracks_both_ancestor_titles() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        app.enter_or_play_selected();
        finish_select_list_load(&mut app);
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        assert!(in_settings_stack(&app.select.folder_stack));
        let before = app.select_snapshot().directory;
        let child = before.strip_prefix("練習 > Select > ").unwrap();

        let mut update = definition();
        update.title = "Training".into();
        update.items[0].title = Some("Choose".into());
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        assert!(!app.select.list_loader.loading());
        assert_eq!(app.select_snapshot().directory, format!("Training > Choose > {child}"));
        app.render_current_scene(None);
        assert!(client.outgoing.is_empty());
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 3);
        let closed = client.event();
        assert_eq!((closed.event, closed.focus.revision), ("folder.closed", 2));
        finish_select_list_load(&mut app);
        assert!(client.outgoing.is_empty());
    });
}
