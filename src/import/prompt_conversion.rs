use crate::import::ImportedPrompt;
use crate::state::{
    PromptDataType, PromptDateConfig, PromptDateDefaultKind, PromptDateTimeConfig,
    PromptNumberConfig, PromptPredefinedValuesConfig, PromptStringConfig, PromptTimeConfig,
    ReportPrompt,
};

/// Stores the result of converting Cognos prompts into Akhsia prompt definitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromptConversionResult {
    /// Converted Akhsia prompt definitions.
    pub(crate) prompts: Vec<ReportPrompt>,
    /// Imported prompt comments annotated with conversion warnings.
    pub(crate) annotated_imported_prompts: Vec<ImportedPrompt>,
}

/// Converts imported Cognos prompts into Akhsia prompt definitions.
pub(crate) fn convert_imported_prompts(
    imported_prompts: &[ImportedPrompt],
) -> PromptConversionResult {
    let mut converted = Vec::new();
    let mut annotated = Vec::new();
    let mut used_names = Vec::<String>::new();

    for imported_prompt in imported_prompts {
        let mut annotated_prompt = imported_prompt.clone();
        let variable_name = unique_prompt_name(&imported_prompt.name, &used_names);
        match convert_prompt_data_type(imported_prompt) {
            Some(data_type) => {
                used_names.push(variable_name.clone());
                converted.push(ReportPrompt {
                    variable_name,
                    prompt_message: imported_prompt.label.clone(),
                    help_text: imported_prompt.source_path.as_ref().map(|source_path| {
                        format!(
                            "Imported from Cognos {}: {source_path}",
                            imported_prompt
                                .source_kind
                                .as_deref()
                                .unwrap_or("prompt source")
                        )
                    }),
                    data_type,
                });
            }
            None => {
                annotated_prompt.import_warning = Some(format!(
                    "Prompt was not imported because Akhsia does not support Cognos prompt type '{}'.",
                    imported_prompt.prompt_type
                ));
            }
        }
        annotated.push(annotated_prompt);
    }

    PromptConversionResult {
        prompts: converted,
        annotated_imported_prompts: annotated,
    }
}

/// Converts one imported prompt into an Akhsia prompt data type.
fn convert_prompt_data_type(imported_prompt: &ImportedPrompt) -> Option<PromptDataType> {
    if is_picklist_prompt(imported_prompt) {
        return Some(PromptDataType::PredefinedValues(
            PromptPredefinedValuesConfig { values: Vec::new() },
        ));
    }

    match imported_prompt.prompt_type.as_str() {
        "string" => Some(PromptDataType::String(PromptStringConfig {
            default_value: cleaned_default_value(imported_prompt),
            min_length: None,
            max_length: None,
        })),
        "number" => Some(PromptDataType::Number(PromptNumberConfig {
            default_value: cleaned_default_value(imported_prompt),
            min_value: None,
            max_value: None,
        })),
        "date" => Some(PromptDataType::Date(date_config(imported_prompt))),
        "time" => Some(PromptDataType::Time(time_config(imported_prompt))),
        "datetime" | "date-time" => {
            Some(PromptDataType::DateTime(date_time_config(imported_prompt)))
        }
        _ => None,
    }
}

/// Returns whether one Cognos prompt should become a static Akhsia picklist.
fn is_picklist_prompt(imported_prompt: &ImportedPrompt) -> bool {
    imported_prompt
        .source_kind
        .as_deref()
        .is_some_and(|source_kind| source_kind.to_ascii_lowercase().contains("picklist"))
}

/// Builds date prompt configuration from an imported default value.
fn date_config(imported_prompt: &ImportedPrompt) -> PromptDateConfig {
    let Some(default_value) = cleaned_default_value(imported_prompt) else {
        return PromptDateConfig::default();
    };
    let Some(date_format) = guess_date_format(&default_value) else {
        return PromptDateConfig::default();
    };
    PromptDateConfig {
        default_kind: PromptDateDefaultKind::TypeIn,
        default_value: Some(default_value),
        date_format,
        ..PromptDateConfig::default()
    }
}

/// Builds time prompt configuration from an imported default value.
fn time_config(imported_prompt: &ImportedPrompt) -> PromptTimeConfig {
    let Some(default_value) = cleaned_default_value(imported_prompt) else {
        return PromptTimeConfig::default();
    };
    let Some(time_format) = guess_time_format(&default_value) else {
        return PromptTimeConfig::default();
    };
    PromptTimeConfig {
        default_value: Some(default_value),
        time_format,
        ..PromptTimeConfig::default()
    }
}

/// Builds date-time prompt configuration from an imported default value.
fn date_time_config(imported_prompt: &ImportedPrompt) -> PromptDateTimeConfig {
    let Some(default_value) = cleaned_default_value(imported_prompt) else {
        return PromptDateTimeConfig::default();
    };
    let Some((date_value, time_value, date_time_format)) = guess_date_time_parts(&default_value)
    else {
        return PromptDateTimeConfig::default();
    };
    PromptDateTimeConfig {
        date_default_kind: PromptDateDefaultKind::TypeIn,
        default_date: Some(date_value),
        default_time: Some(time_value),
        date_time_format,
        ..PromptDateTimeConfig::default()
    }
}

/// Returns a non-empty imported default value.
fn cleaned_default_value(imported_prompt: &ImportedPrompt) -> Option<String> {
    imported_prompt
        .value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

/// Guesses an Akhsia date format for common Cognos default values.
fn guess_date_format(value: &str) -> Option<String> {
    let parts = value.split('-').collect::<Vec<_>>();
    if parts.len() == 3
        && parts[0].len() == 4
        && parts[1].len() == 2
        && parts[2].len() == 2
        && parts
            .iter()
            .all(|part| part.chars().all(|character| character.is_ascii_digit()))
    {
        return Some(String::from("YYYY-MM-DD"));
    }

    let parts = value.split('/').collect::<Vec<_>>();
    if parts.len() == 3
        && parts[2].len() == 4
        && parts
            .iter()
            .all(|part| part.chars().all(|character| character.is_ascii_digit()))
    {
        let month = if parts[0].len() == 2 { "MM" } else { "M" };
        let day = if parts[1].len() == 2 { "DD" } else { "D" };
        return Some(format!("{month}/{day}/YYYY"));
    }

    None
}

/// Guesses an Akhsia time format for common Cognos default values.
fn guess_time_format(value: &str) -> Option<String> {
    if value.contains('.') {
        return None;
    }
    let time = value.split_whitespace().next().unwrap_or(value);
    let parts = time.split(':').collect::<Vec<_>>();
    if parts.len() == 3
        && parts.iter().all(|part| {
            matches!(part.len(), 1 | 2) && part.chars().all(|character| character.is_ascii_digit())
        })
    {
        let hour = if parts[0].len() == 2 { "HH" } else { "H" };
        let minute = if parts[1].len() == 2 { "mm" } else { "m" };
        let second = if parts[2].len() == 2 { "ss" } else { "s" };
        return Some(format!("{hour}:{minute}:{second}"));
    }
    None
}

/// Guesses Akhsia date-time pieces for common Cognos default values.
fn guess_date_time_parts(value: &str) -> Option<(String, String, String)> {
    let (date_value, time_value) = value.split_once(' ')?;
    if time_value.contains('.') {
        return None;
    }
    let date_format = guess_date_format(date_value)?;
    let time_format = guess_time_format(time_value)?;
    Some((
        date_value.to_string(),
        time_value.to_string(),
        format!("{date_format} {time_format}"),
    ))
}

/// Returns a unique non-empty prompt variable name.
fn unique_prompt_name(raw_name: &str, used_names: &[String]) -> String {
    let base_name = sanitize_prompt_name(raw_name);
    if !used_names.iter().any(|name| name == &base_name) {
        return base_name;
    }

    let mut suffix = 2;
    loop {
        let candidate = format!("{base_name}_{suffix}");
        if !used_names.iter().any(|name| name == &candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Normalizes Cognos prompt names into Akhsia variable identifiers.
fn sanitize_prompt_name(raw_name: &str) -> String {
    let mut output = raw_name
        .trim()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    while output.contains("__") {
        output = output.replace("__", "_");
    }
    let output = output.trim_matches('_').to_string();
    if output.is_empty() {
        String::from("prompt")
    } else {
        output
    }
}

#[cfg(test)]
mod tests {
    use crate::import::ImportedPrompt;
    use crate::state::PromptDataType;

    use super::{convert_imported_prompts, guess_date_format, guess_time_format};

    /// Builds one imported prompt for conversion tests.
    fn imported_prompt(name: &str, prompt_type: &str, value: Option<&str>) -> ImportedPrompt {
        ImportedPrompt {
            name: name.to_string(),
            label: format!("{name} label"),
            value: value.map(ToOwned::to_owned),
            prompt_type: prompt_type.to_string(),
            database_type: None,
            source_kind: Some(String::from("Type-in prompt")),
            source_path: None,
            sort_order: None,
            sql_token: None,
            import_warning: None,
        }
    }

    #[test]
    fn type_in_prompts_are_converted_to_matching_akhsia_types() {
        /*
         * IMR imports already parse prompt records independently from the UI.
         * This conversion step should preserve every prompt type Akhsia can
         * collect at runtime instead of leaving the user to recreate them.
         */
        let result = convert_imported_prompts(&[
            imported_prompt("customer", "string", Some("abc")),
            imported_prompt("order", "number", Some("0")),
            imported_prompt("start_date", "date", Some("2026-05-15")),
            imported_prompt("start_time", "time", Some("10:22:43")),
            imported_prompt("start_at", "datetime", Some("2026-05-15 10:22:43")),
        ]);

        assert_eq!(result.prompts.len(), 5);
        assert!(matches!(
            result.prompts[0].data_type,
            PromptDataType::String(_)
        ));
        assert!(matches!(
            result.prompts[1].data_type,
            PromptDataType::Number(_)
        ));
        assert!(matches!(
            result.prompts[2].data_type,
            PromptDataType::Date(_)
        ));
        assert!(matches!(
            result.prompts[3].data_type,
            PromptDataType::Time(_)
        ));
        assert!(matches!(
            result.prompts[4].data_type,
            PromptDataType::DateTime(_)
        ));
    }

    #[test]
    fn picklist_prompts_convert_to_empty_invalid_predefined_value_prompts() {
        /*
         * Cognos file/catalog picklists are dynamic and their backing values
         * are not stored in the IMR in a way Akhsia can reuse. Importing them
         * as empty picklists preserves the prompt contract while forcing the
         * user to supply valid choices before the report can run.
         */
        let mut prompt = imported_prompt("warehouse", "string", None);
        prompt.source_kind = Some(String::from("Catalog picklist"));
        let result = convert_imported_prompts(&[prompt]);

        assert_eq!(result.prompts.len(), 1);
        match &result.prompts[0].data_type {
            PromptDataType::PredefinedValues(config) => assert!(config.values.is_empty()),
            other => panic!("Expected predefined values prompt, got {other:?}"),
        }
    }

    #[test]
    fn unsupported_prompt_types_are_annotated_and_not_imported() {
        /*
         * Unknown Cognos prompt types should remain visible in SQL comments,
         * but creating broken runtime prompt definitions would make the report
         * harder to repair.
         */
        let result = convert_imported_prompts(&[imported_prompt(
            "duration",
            "interval",
            Some("000 00:00:00.000"),
        )]);

        assert!(result.prompts.is_empty());
        assert!(
            result.annotated_imported_prompts[0]
                .import_warning
                .as_deref()
                .is_some_and(|warning| warning.contains("interval"))
        );
    }

    #[test]
    fn common_date_and_time_formats_are_guessed_from_defaults() {
        /*
         * Cognos stores only a value in many prompt records. The importer uses
         * conservative format guesses and discards defaults when Akhsia cannot
         * represent the original format exactly, such as fractional seconds.
         */
        assert_eq!(
            guess_date_format("2026-05-15").as_deref(),
            Some("YYYY-MM-DD")
        );
        assert_eq!(guess_date_format("5/2/2026").as_deref(), Some("M/D/YYYY"));
        assert_eq!(guess_time_format("10:22:43").as_deref(), Some("HH:mm:ss"));
        assert!(guess_time_format("10:22:43.000").is_none());
    }
}
