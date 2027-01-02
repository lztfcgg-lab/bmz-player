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
