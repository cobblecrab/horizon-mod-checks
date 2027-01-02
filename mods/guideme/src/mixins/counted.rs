fn counted(result: R<i32>) -> R<i32> {
    let count = ::mod_guideme::commands::counted();
    result.map(|said| count.unwrap_or(said))
}
