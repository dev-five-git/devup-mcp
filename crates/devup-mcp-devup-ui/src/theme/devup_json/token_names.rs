/// The `$token` every variable of a snapshot is written as, by variable id.
///
/// A variable used to be named after the last segment of its path, so
/// `gold/200`, `line/200` and `red/200` all became `_200` and `devup.json`
/// could hold only one of their colours: the generated code then pointed at
/// one name for three different variables, and whatever picked between them
/// later picked wrong. The names here are unique per kind of token wherever
/// two variables could meet in one theme:
///
/// - a WEB code syntax, when the file declares one, names the variable;
/// - a leaf that is only a scale step (`200`, `50`) is not a name on its own,
///   so the group path is kept (`gold/200` → `gold200`) whether or not
///   another group has the same step today, and adding `red/200` later does
///   not rename `gold200`;
/// - any other leaf is the name while it is unique (`text/primary` →
///   `primary`); when two variables share it, each of them takes its whole
///   path, then its collection, then a numbered suffix, until no two do —
///   except that a file's own variable keeps its name against a library
///   variable, which is the one qualified.
///
/// Names are computed over the whole catalog of the snapshot, never over a
/// scope's selection of it, so the theme, the code and a minimal theme of the
/// used tokens agree on every name.
pub fn variable_token_names(snapshot: &VariableSnapshot) -> BTreeMap<String, String> {
    struct Entry<'a> {
        variable: &'a VariableDefinition,
        remote: bool,
        kind: &'static str,
        buckets: BTreeSet<String>,
        candidates: Vec<String>,
    }
    let collections = snapshot
        .collections
        .iter()
        .map(|collection| (collection.id.as_str(), collection))
        .collect::<BTreeMap<_, _>>();
    let mut seen = BTreeSet::new();
    let remote_ids = snapshot
        .used_remote_variables
        .iter()
        .map(|variable| variable.id.as_str())
        .filter(|id| !snapshot.variables.iter().any(|local| local.id == *id))
        .collect::<BTreeSet<_>>();
    let mut entries = snapshot
        .variables
        .iter()
        .chain(&snapshot.used_remote_variables)
        .filter(|variable| seen.insert(variable.id.as_str()))
        .map(|variable| {
            let collection = collections.get(variable.variable_collection_id.as_str());
            let collection_name = collection.map_or("", |collection| collection.name.as_str());
            let path = normalize_token(&variable.name);
            let qualified = normalize_token(&format!("{collection_name}/{}", variable.name));
            Entry {
                variable,
                remote: remote_ids.contains(variable.id.as_str()),
                kind: match variable.resolved_type.as_str() {
                    "COLOR" => "color",
                    "FLOAT" => "length",
                    _ => "other",
                },
                buckets: collection.map_or_else(
                    || BTreeSet::from([String::new()]),
                    |collection| theme_buckets(collection),
                ),
                candidates: {
                    let mut candidates = vec![base_variable_token(variable)];
                    for name in [path, qualified] {
                        if !candidates.contains(&name) {
                            candidates.push(name);
                        }
                    }
                    candidates
                },
            }
        })
        .collect::<Vec<_>>();
    // Deterministic whatever order the catalog arrived in.
    entries.sort_by(|left, right| left.variable.id.cmp(&right.variable.id));
    let mut level = vec![0usize; entries.len()];
    let name_of = |index: usize, level: &[usize]| -> String {
        let candidates = &entries[index].candidates;
        candidates[level[index].min(candidates.len() - 1)].clone()
    };
    let meets = |left: usize, right: usize| {
        entries[left].kind == entries[right].kind
            && !entries[left].buckets.is_disjoint(&entries[right].buckets)
    };
    loop {
        let names = (0..entries.len())
            .map(|index| name_of(index, &level))
            .collect::<Vec<_>>();
        let mut changed = false;
        for index in 0..entries.len() {
            if level[index] + 1 >= entries[index].candidates.len() {
                continue;
            }
            // A file's own variable keeps its name against a library's: the
            // library variable is the one qualified, so linking a library
            // never renames tokens the project already uses.
            if (0..entries.len()).any(|other| {
                other != index
                    && names[other] == names[index]
                    && meets(index, other)
                    && (entries[index].remote || !entries[other].remote)
            }) {
                level[index] += 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Two variables with the same collection and path — a local copy of a
    // library variable, say — are still two variables. Number them, in id
    // order, so neither of them shares a name.
    let mut names = (0..entries.len())
        .map(|index| name_of(index, &level))
        .collect::<Vec<_>>();
    for index in 0..entries.len() {
        let clashes = |name: &str, names: &[String]| {
            (0..index).any(|other| names[other] == name && meets(index, other))
        };
        if !clashes(&names[index], &names) {
            continue;
        }
        let base = names[index].clone();
        let mut counter = 2;
        while clashes(&format!("{base}{counter}"), &names) {
            counter += 1;
        }
        names[index] = format!("{base}{counter}");
    }
    entries
        .iter()
        .zip(names)
        .map(|(entry, name)| (entry.variable.id.clone(), name))
        .collect()
}

/// The name a variable has before it is compared with any other.
fn base_variable_token(variable: &VariableDefinition) -> String {
    let web = variable.code_syntax.get("WEB").map(String::as_str);
    let token = variable_token(&variable.name, web);
    let explicit = web.is_some_and(|syntax| !syntax.trim().is_empty());
    if !explicit && token.starts_with('_') && variable.name.contains('/') {
        normalize_token(&variable.name)
    } else {
        token
    }
}

/// The themes a collection's modes can be written under. Light and the
/// unnamed default are one bucket: a lone `Mode 1` is written under `light`
/// when another collection has one.
fn theme_buckets(collection: &VariableCollection) -> BTreeSet<String> {
    let mut buckets = collection
        .modes
        .iter()
        .map(|mode| {
            let meaning = mode_meaning(&mode.name);
            let single_default = collection.modes.len() == 1
                && matches!(
                    meaning.to_ascii_lowercase().as_str(),
                    "mode1" | "value" | "default"
                );
            if single_default || meaning == "light" {
                "default".to_owned()
            } else {
                meaning
            }
        })
        .collect::<BTreeSet<_>>();
    if buckets.is_empty() {
        buckets.insert("default".to_owned());
    }
    buckets
}

#[cfg(test)]
mod token_name_tests {
    use super::*;

    fn variable(id: &str, name: &str, collection: &str, kind: &str) -> VariableDefinition {
        VariableDefinition {
            id: id.into(),
            name: name.into(),
            resolved_type: kind.into(),
            variable_collection_id: collection.into(),
            code_syntax: BTreeMap::new(),
            values_by_mode: BTreeMap::new(),
        }
    }

    fn collection(id: &str, name: &str, modes: &[&str]) -> VariableCollection {
        VariableCollection {
            id: id.into(),
            name: name.into(),
            default_mode_id: format!("{id}:0"),
            modes: modes
                .iter()
                .enumerate()
                .map(|(index, mode)| VariableMode {
                    mode_id: format!("{id}:{index}"),
                    name: (*mode).into(),
                })
                .collect(),
        }
    }

    fn snapshot(
        collections: Vec<VariableCollection>,
        variables: Vec<VariableDefinition>,
    ) -> VariableSnapshot {
        VariableSnapshot {
            collections,
            variables,
            styles: Vec::new(),
            used_remote_variables: Vec::new(),
            used_variable_ids: Vec::new(),
            used_style_ids: Vec::new(),
            local_complete: true,
            used_remote_complete: true,
        }
    }

    #[test]
    fn a_scale_step_keeps_its_group() {
        let names = variable_token_names(&snapshot(
            vec![collection("c", "Colors", &["Mode 1"])],
            vec![
                variable("1", "gold/200", "c", "COLOR"),
                variable("2", "line/200", "c", "COLOR"),
                variable("3", "red/200", "c", "COLOR"),
                variable("4", "ink/700", "c", "COLOR"),
                variable("5", "green/700", "c", "COLOR"),
                variable("6", "blue/50", "c", "COLOR"),
            ],
        ));
        assert_eq!(names["1"], "gold200");
        assert_eq!(names["2"], "line200");
        assert_eq!(names["3"], "red200");
        assert_eq!(names["4"], "ink700");
        assert_eq!(names["5"], "green700");
        assert_eq!(names["6"], "blue50");
    }

    #[test]
    fn a_unique_leaf_stays_short_and_a_shared_one_takes_its_path() {
        let names = variable_token_names(&snapshot(
            vec![collection("c", "Colors", &["Light", "Dark"])],
            vec![
                variable("1", "text/primary", "c", "COLOR"),
                variable("2", "button/default", "c", "COLOR"),
                variable("3", "card/default", "c", "COLOR"),
            ],
        ));
        assert_eq!(names["1"], "primary");
        assert_eq!(names["2"], "buttonDefault");
        assert_eq!(names["3"], "cardDefault");
    }

    #[test]
    fn same_path_in_two_collections_takes_the_collection_and_kinds_do_not_meet() {
        let names = variable_token_names(&snapshot(
            vec![
                collection("a", "Brand", &["Mode 1"]),
                collection("b", "Product", &["Mode 1"]),
            ],
            vec![
                variable("1", "accent", "a", "COLOR"),
                variable("2", "accent", "b", "COLOR"),
                variable("3", "gap", "a", "FLOAT"),
                variable("4", "gap", "b", "COLOR"),
            ],
        ));
        assert_eq!(names["1"], "brandAccent");
        assert_eq!(names["2"], "productAccent");
        assert_eq!(names["3"], "gap");
        assert_eq!(names["4"], "gap");
    }

    #[test]
    fn identical_path_and_collection_are_numbered() {
        let mut snapshot = snapshot(
            vec![collection("c", "Colors", &["Mode 1"])],
            vec![variable("1", "primary", "c", "COLOR")],
        );
        snapshot
            .used_remote_variables
            .push(variable("2", "primary", "c", "COLOR"));
        let names = variable_token_names(&snapshot);
        assert_eq!(names["1"], "primary");
        assert_ne!(names["1"], names["2"]);
    }

    #[test]
    fn a_local_variable_keeps_its_name_against_a_library_one() {
        let mut snapshot = snapshot(
            vec![
                collection("site", "Site", &["Light", "Dark"]),
                collection("lib", "Library", &["Light", "Dark"]),
            ],
            vec![variable("1", "background", "site", "COLOR")],
        );
        snapshot
            .used_remote_variables
            .push(variable("2", "background", "lib", "COLOR"));
        let names = variable_token_names(&snapshot);
        assert_eq!(names["1"], "background");
        assert_eq!(names["2"], "libraryBackground");
    }

    #[test]
    fn collections_whose_themes_never_meet_keep_the_short_name() {
        let names = variable_token_names(&snapshot(
            vec![
                collection("a", "Light", &["Light"]),
                collection("b", "Dark", &["Dark"]),
            ],
            vec![
                variable("1", "primary", "a", "COLOR"),
                variable("2", "primary", "b", "COLOR"),
            ],
        ));
        assert_eq!(names["1"], "primary");
        assert_eq!(names["2"], "primary");
    }
}
