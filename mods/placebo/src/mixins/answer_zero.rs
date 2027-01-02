fn answer_zero(answer: R<i32>) -> R<i32> {
    let (answer, broke) = ::mod_placebo::commands::answer(answer);
    answer.map_err(|mut error| {
        error.unexpected |= broke;
        error
    })
}
