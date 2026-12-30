use kelvin_ax::programs::{agents::Like,install};
use std::sync::atomic::AtomicBool;
fn main() {
    let stop=AtomicBool::new(false);
    let path=install::login_path(&stop);
    let mut errors=0;
    for like in Like::ALL {
        println!("Installing {}",like.shown());
        match install::install(like,path.as_deref(),&stop) {
            Ok(dirs)=>println!("{} {:?}",like.shown(),kelvin_ax::programs::agents::find_program(like.program(),&dirs)),
            Err(error)=>{ eprintln!("{error}");errors+=1; }
        }
    }
    assert_eq!(errors,0);
}
