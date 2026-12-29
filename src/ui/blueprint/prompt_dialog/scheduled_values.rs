//! Resolves scheduled prompt rules through the same format language as runtime widgets.

use crate::formatting::moment::parts_of;
use crate::prompt_format::{PromptFormat, PromptFormatKind, date_with_time, default_date};
use crate::scheduler::configuration::PromptRule;
use crate::state::{PromptDataType, ReportPrompt};
use relm4::gtk::glib;
use std::collections::{BTreeMap, HashMap};

/// Resolves and validates every actual prompt value without opening GTK widgets.
pub(crate) fn resolve(
    prompts: &[ReportPrompt],
    rules: &BTreeMap<String, PromptRule>,
    scheduled_at: i64,
) -> Result<HashMap<String, String>, String> {
    let instant = glib::DateTime::from_unix_utc(scheduled_at)
        .map_err(|e| e.to_string())?
        .to_local()
        .map_err(|e| e.to_string())?;
    let mut result = HashMap::new();
    for prompt in prompts {
        let rule = rules
            .get(&prompt.variable_name)
            .ok_or_else(|| format!("Set run options for prompt {}.", prompt.variable_name))?;
        let value = match rule {
            PromptRule::Fixed(value) => value.clone(),
            PromptRule::Automatic => automatic(prompt, &instant)?,
        };
        validate_value(prompt, &value)
            .map_err(|error| format!("Prompt {}: {error}", prompt.variable_name))?;
        result.insert(prompt.variable_name.clone(), value);
    }
    Ok(result)
}

/// Computes today/now-style values against the scheduled occurrence, including catch-up.
fn automatic(prompt: &ReportPrompt, instant: &glib::DateTime) -> Result<String, String> {
    let at = parts_of(instant);
    let (kind, format, date) = match &prompt.data_type {
        PromptDataType::Date(config) => (PromptFormatKind::Date, &config.date_format, default_date(&config.default_kind, &at)),
        PromptDataType::Time(config) => (PromptFormatKind::Time, &config.time_format, None),
        PromptDataType::DateTime(config) => {
            (PromptFormatKind::DateTime, &config.date_time_format, default_date(&config.date_default_kind, &at))
        }
        _ => {
            return Err(format!("Prompt {} does not support an automatic date/time value.", prompt.variable_name));
        }
    };
    // A typed-in date is the day of the run.
    let value = date.map_or(at.clone(), |date| date_with_time(&date, &at));
    Ok(PromptFormat::new(kind, format)?.write(&value))
}

/// Validates runtime values rather than trusting only the editor's input controls.
pub(crate) fn validate_value(prompt: &ReportPrompt, value: &str) -> Result<(), String> {
    if !crate::prompt_validation::validate_prompt(prompt).is_valid() {
        return Err("Invalid prompt configuration".into());
    }
    match &prompt.data_type {
        PromptDataType::String(config) => {
            let count = value.chars().count() as u64;
            if config.min_length.is_some_and(|min| count < min as u64)
                || config.max_length.is_some_and(|max| count > max as u64)
            {
                return Err("Value is outside the allowed length.".into());
            }
        }
        PromptDataType::Number(config) => {
            let number: f64 = value.trim().parse().map_err(|_| "Enter a number")?;
            if !number.is_finite()
                || config
                    .min_value
                    .as_ref()
                    .is_some_and(|min| min.parse::<f64>().is_ok_and(|min| number < min))
                || config
                    .max_value
                    .as_ref()
                    .is_some_and(|max| max.parse::<f64>().is_ok_and(|max| number > max))
            {
                return Err("Number is outside the allowed range.".into());
            }
        }
        PromptDataType::Date(config) => {
            PromptFormat::new(PromptFormatKind::Date, &config.date_format)?.read(value)?;
        }
        PromptDataType::Time(config) => {
            PromptFormat::new(PromptFormatKind::Time, &config.time_format)?.read(value)?;
        }
        PromptDataType::DateTime(config) => {
            PromptFormat::new(PromptFormatKind::DateTime, &config.date_time_format)?.read(value)?;
        }
        PromptDataType::PredefinedValues(config) => {
            if !config.values.iter().any(|allowed| allowed == value) {
                return Err("Select one of the configured values.".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PromptDateDefaultKind;
    /// Automatic rules resolve to concrete historical values, not today's wall clock.
    #[test]
    fn automatic_values_use_occurrence_and_report_format() {
        let prompt = ReportPrompt {
            variable_name: "date".into(),
            prompt_message: "Date".into(),
            help_text: None,
            data_type: PromptDataType::Date(crate::state::PromptDateConfig {
                default_kind: PromptDateDefaultKind::Today,
                default_value: None,
                date_format: "MM/DD/YYYY".into(),
            }),
        };
        let at = 1_700_000_000;
        let actual = resolve(
            &[prompt.clone()],
            &BTreeMap::from([("date".into(), PromptRule::Automatic)]),
            at,
        )
        .unwrap();
        let instant = glib::DateTime::from_unix_utc(at)
            .unwrap()
            .to_local()
            .unwrap();
        assert_eq!(
            actual["date"],
            format!(
                "{:02}/{:02}/{:04}",
                instant.month(),
                instant.day_of_month(),
                instant.year()
            )
        );
        assert!(actual["date"].ends_with("2023"));
        assert!(
            resolve(
                &[prompt],
                &BTreeMap::from([("date".into(), PromptRule::Fixed("bad date".into()))]),
                at
            )
            .is_err()
        );
    }
}
