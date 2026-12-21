use projects::MainMetric;
use store::{LocalExperiment, Store};
use system::error::Result;

pub fn refusal(
    store: &Store,
    experiment: &LocalExperiment,
    metric: &MainMetric,
) -> Result<Option<String>> {
    let id = &experiment.id;
    let tree = match crate::view::saved(store, id)?.markup() {
        Some(markup) => match crate::view::compile(&markup) {
            Ok(compiled) => Some(compiled.tree),
            Err(problem) => {
                return Ok(Some(format!(
                    "Run not started. {}",
                    problem.text(
                        &format!("of {id}"),
                        &format!(
                            "Run `orx exp view set {id} --file PATH` with a view this orx reads."
                        ),
                    )
                )))
            }
        },
        None => None,
    };
    let leads = tree.as_ref().is_some_and(|tree| {
        tree["headline"][0] == metric.name.as_str()
            && tree["signals"][metric.name.as_str()]["better"] == metric.better.as_str()
    });
    if leads {
        return Ok(None);
    }
    let MainMetric {
        name,
        label,
        better,
    } = metric;
    let better = better.as_str();
    Ok(Some(format!(
        "Run not started. This project compares every experiment on `{name}` ({label}, {better} is better), and the view of `{}` ({id}) does not lead with it. Print the view with `orx exp view get {id}`, declare `<signal name=\"{name}\" label=\"{label}\" better=\"{better}\" />`, put `{name}` first in `<view headline=\"{name} …\">`, and save it with `orx exp view set {id} --file PATH`. Then launch again. Keep the run's own measure as a second signal; a run that improves nothing reports `{name}` unchanged.",
        experiment.slug
    )))
}
