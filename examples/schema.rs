//! The typed publications and messages shared by the page and the game.
use exact_game_web::schema::Bridge;
#[cfg(not(studio_preview))]
use rogue_shooter_exact::{
    online,
    preferences::{OPTIONS, PICTURE},
    TheGame, PANEL, SEED, TAB,
};

#[cfg(not(studio_preview))]
fn main() {
    Bridge::new(&[
        "map", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "retry",
    ])
    .publication(PANEL)
    .publication(TAB)
    .message_in(OPTIONS)
    .message_in(PICTURE)
    .message_in(online::RECEIVE)
    .message_in(rogue_shooter_exact::crosswind::session::RECEIVE)
    .message_out(online::SEND)
    .print::<TheGame>(SEED);
}

#[cfg(studio_preview)]
fn main() {
    use rogue_shooter_exact::{studio, SEED};
    studio::export_basin()
        .expect("Basin export failed. fix: check the assets and target/levels permissions");
    Bridge::new(&[])
        .message_in(studio::CAMERA)
        .print::<studio::Preview>(SEED);
}
