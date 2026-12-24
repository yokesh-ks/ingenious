//! Prints the TypeScript declarations for the React app (#739).
//! Run through `scripts/gen-web-types.sh`.

fn main() {
    print!("{}", api_types::typescript_bindings());
}
