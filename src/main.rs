use bevy::prelude::*;
use merge_game::GamePlugin;

// Desktop development entry point. The shipping entry points are the mobile
// crate (`mobile/`): Android via cargo-apk/xbuild, iOS via the Xcode project.
fn main() {
    App::new()
        .insert_resource(ClearColor(Color::linear_rgb(0.05, 0.06, 0.08)))
        .add_plugins(
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Merge Game".to_string(),
                    resolution: (720u32, 1280u32).into(),
                    ..default()
                }),
                ..default()
            }),
        )
        .add_plugins(GamePlugin)
        .run();
}
