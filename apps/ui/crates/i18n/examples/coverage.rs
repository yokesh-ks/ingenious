//! Prints how much of the English catalogue each language covers, and
//! whether it is offered (Issue #643). `scripts/check-ui.sh` runs it.

fn main() {
    let report: Vec<String> = i18n::CATALOGUES
        .iter()
        .map(|locale| {
            let coverage = i18n::coverage(locale.id) * 100.0;
            let offered = coverage >= i18n::OFFER_AT * 100.0;
            format!(
                "{} {coverage:.0}%{}",
                locale.id,
                if offered { "" } else { " (not offered)" }
            )
        })
        .collect();
    println!("i18n coverage: {}", report.join(", "));
}
