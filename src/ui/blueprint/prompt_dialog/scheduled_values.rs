//! Resolves scheduled prompt rules through the same format language as runtime widgets.

use crate::formatting::moment::parts_of;
use crate::prompt_format::{date_with_time, default_date, default_time};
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
        let value = checked_value(prompt, &value)
            .map_err(|error| format!("Prompt {}: {error}", prompt.variable_name))?;
        result.insert(prompt.variable_name.clone(), value);
    }
    Ok(result)
}

/// Computes today/now-style values against the scheduled occurrence, including catch-up.
fn automatic(prompt: &ReportPrompt, instant: &glib::DateTime) -> Result<String, String> {
    let at = parts_of(instant);
    // A default that is typed in is the moment of the run.
    let (format, date, time) = match &prompt.data_type {
        PromptDataType::Date(config) => (config.format()?, default_date(config.default_kind, &at), None),
        PromptDataType::Time(config) => (config.format()?, None, default_time(config.default_kind, &at)),
        PromptDataType::DateTime(config) => {
            (config.format()?, default_date(config.date_default_kind, &at), default_time(config.time_default_kind, &at))
        }
        _ => {
            return Err(format!("Prompt {} does not support an automatic date/time value.", prompt.variable_name));
        }
    };
    let value = date_with_time(date.as_ref().unwrap_or(&at), time.as_ref().unwrap_or(&at));
    Ok(format.write(&value))
}

/// Validates runtime values rather than trusting only the editor's input controls. Gives the value for the query: names of
/// a date or time are spelled as the format writes them.
fn checked_value(prompt: &ReportPrompt, value: &str) -> Result<String, String> {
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
            return Ok(config.format()?.read(value)?.1);
        }
        PromptDataType::Time(config) => {
            return Ok(config.format()?.read(value)?.1);
        }
        PromptDataType::DateTime(config) => {
            return Ok(config.format()?.read(value)?.1);
        }
        PromptDataType::PredefinedValues(config) => {
            if !config.values.iter().any(|allowed| allowed == value) {
                return Err("Select one of the configured values.".into());
            }
        }
    }
    Ok(value.to_string())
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
                ..crate::state::PromptDateConfig::default()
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

    /// A fixed value gets the spelling of the format, as in the prompt window, and a standard time is used.
    #[test]
    fn dates_and_times_are_written_as_their_format_says() {
        let prompt = |data_type| ReportPrompt { variable_name: "p".into(), prompt_message: "p".into(), help_text: None, data_type };
        let value = |data_type, rule| {
            resolve(&[prompt(data_type)], &BTreeMap::from([("p".into(), rule)]), 1_700_000_000).unwrap().remove("p").unwrap()
        };
        let month = crate::state::PromptDateConfig {
            date_format: "MMMM".into(),
            language: Some("de".into()),
            ..crate::state::PromptDateConfig::default()
        };
        assert_eq!(value(PromptDataType::Date(month), PromptRule::Fixed("january".into())), "Januar");
        let noon = crate::state::PromptTimeConfig {
            default_kind: crate::state::PromptTimeDefaultKind::Noon,
            ..crate::state::PromptTimeConfig::default()
        };
        assert_eq!(value(PromptDataType::Time(noon), PromptRule::Automatic), "12:00:00");
        let end = crate::state::PromptDateTimeConfig {
            date_default_kind: PromptDateDefaultKind::Today,
            time_default_kind: crate::state::PromptTimeDefaultKind::EndOfDay,
            ..crate::state::PromptDateTimeConfig::default()
        };
        assert!(value(PromptDataType::DateTime(end), PromptRule::Automatic).ends_with(" 23:59:59"));
    }
}
