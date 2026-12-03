#[macroquad::main("Arena-sim")]
async fn main() {
    loop {
        macroquad::prelude::next_frame().await
    }
}
