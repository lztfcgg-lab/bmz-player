use super::*;
use crate::app::SelectAction;

fn type_query(app: &mut WinitApp) {
    app.set_search_mode(true);
    app.paste_select_search("Original");
}

fn expect_hit(app: &mut WinitApp) {
    finish_select_list_load(app);
    assert!(!app.select.search.is_active());
    assert!(!app.select_source_removed());
    assert_eq!(app.select.search.history().back().unwrap(), "Original");
    assert_eq!(parse_search_query(app.select.folder_stack.last().unwrap()), Some("Original"));
    assert!(app.selected_chart_row().is_some());
    assert!(!app.play_launch_busy());
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_a_menu_during_search_keeps_the_query_on_the_root() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        type_query(&mut app);
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert_eq!(client.event().event, "folder.closed");
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert!(app.select.search.is_active());
        assert_eq!(app.select.search.trimmed_query(), "Original");
        assert!(app.select_source_removed());
        // The replacement row at the root can be a playable song folder.
        app.apply_select_action(SelectAction::AutoplayFolder, None);
        assert!(app.select.autoplay_folder.is_none());
        app.execute_song_search();
        expect_hit(&mut app);
        assert_eq!(app.select.folder_stack.len(), 1);
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn opening_search_after_removal_cannot_autoplay_the_replacement_folder() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert_eq!(client.event().event, "folder.closed");
        assert!(app.select.list_loader.loading());
        // Start typing after the edit wake-up, before the next frame installs the root.
        type_query(&mut app);
        assert!(app.select.search.source_removed());
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        app.apply_select_action(SelectAction::AutoplayFolder, None);
        assert!(app.select.autoplay_folder.is_none());
        assert!(!app.play_launch_busy());
        assert_eq!(app.select.search.trimmed_query(), "Original");
        app.execute_song_search();
        expect_hit(&mut app);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn submitting_during_removal_searches_from_the_surviving_parent() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        type_query(&mut app);
        let mut update = definition();
        update.items[0].kind = Kind::Action;
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        // Submit before the worker can replace the obsolete picker.
        app.execute_song_search();
        expect_hit(&mut app);
        assert_eq!(app.select.folder_stack.len(), 2);
        assert!(in_tool_folder(&app.select.folder_stack));
        assert!(!in_picker(&app.select.folder_stack));
        assert_eq!(client.event().event, "folder.closed");
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_the_parent_of_an_in_flight_search_preserves_the_text() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        type_query(&mut app);
        app.execute_song_search();
        assert!(app.select_navigation_pending());
        let mut reply = client.send_edit(Edit::Remove("tool".into()));
        app.poll_external_folders();
        client.deliver_reply();
        assert_eq!(reply.try_recv(), Ok(Ok(2)));
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert_eq!(app.select.search.trimmed_query(), "Original");
        assert!(app.select.search.history().is_empty());
        app.execute_song_search();
        expect_hit(&mut app);
    });
}
