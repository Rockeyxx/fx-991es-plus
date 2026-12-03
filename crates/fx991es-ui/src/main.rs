fn main() {
    if let Err(err) = fx991es_ui::ui::run() {
        eprintln!("fx991es: {err}");
        std::process::exit(1);
    }
}
