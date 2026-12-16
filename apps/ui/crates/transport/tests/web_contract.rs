//! The connection contract, run against the browser socket. It needs the
//! echo host running and its address in `INGENIOUS_ECHO_URL` at build
//! time; `scripts/check-ui.sh --wasm` starts both.
#![cfg(target_arch = "wasm32")]

use transport::{contract, web::WebConnector};
use wasm_bindgen_test::wasm_bindgen_test;

const URL: Option<&str> = option_env!("INGENIOUS_ECHO_URL");

#[wasm_bindgen_test]
async fn browser_socket_meets_the_contract() {
    let url = URL.expect("set INGENIOUS_ECHO_URL to the echo host's address");
    contract::run_all(|| WebConnector, url).await;
}
