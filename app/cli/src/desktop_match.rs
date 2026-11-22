use window_activation::Window;

/// Shortest literal matching field wins; exact matches naturally rank first.
/// Ignore the active terminal (its title can be the invocation itself), and
/// never choose arbitrarily between equally good windows.
pub fn unique_match<'a, H>(windows: &'a [Window<H>], selector: &str) -> Option<&'a Window<H>> {
    if selector.is_empty() {
        return None;
    }
    let mut best = None;
    let mut shortest = usize::MAX;
    for window in windows.iter().filter(|w| !w.active) {
        let name = window.title.split_once(" - ").map_or(window.title.as_str(), |(name, _)| name);
        let Some(rank) = [name, &window.title, &window.app_id]
            .into_iter()
            .filter(|field| field.contains(selector))
            .map(|field| field.chars().count())
            .min()
        else {
            continue;
        };
        match rank.cmp(&shortest) {
            std::cmp::Ordering::Less => {
                shortest = rank;
                best = Some(window);
            }
            std::cmp::Ordering::Equal => best = None,
            std::cmp::Ordering::Greater => (),
        }
    }
    best
}
