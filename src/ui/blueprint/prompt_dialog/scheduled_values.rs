//! Resolves scheduled prompt rules through the same format language as runtime widgets.

use super::{date_prompt_input as date, time_prompt_input as time};
use crate::scheduler::configuration::PromptRule;
use crate::state::{PromptDataType, PromptDateDefaultKind, ReportPrompt};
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
    match &prompt.data_type {
        PromptDataType::Date(config) => {
            resolve_date(&config.default_kind, &config.date_format, instant)
        }
        PromptDataType::Time(config) => Ok(time_value(&config.time_format, instant)),
        PromptDataType::DateTime(config) => {
            let parts = crate::prompt_validation::split_date_time_format(&config.date_time_format)?;
            Ok(format!(
                "{}{}{}",
                resolve_date(&config.date_default_kind, &parts.date_format, instant)?,
                parts.separator,
                time_value(&parts.time_format, instant)
            ))
        }
        _ => Err(format!(
            "Prompt {} does not support an automatic date/time value.",
            prompt.variable_name
        )),
    }
}

/// Shares smart-date arithmetic with the existing prompt controls.
fn resolve_date(
    kind: &PromptDateDefaultKind,
    format: &str,
    instant: &glib::DateTime,
) -> Result<String, String> {
    let reference =
        date::DateReference::new(instant.year(), instant.month(), instant.day_of_month());
    Ok(match kind {
        PromptDateDefaultKind::Today | PromptDateDefaultKind::TypeIn => {
            date::resolve_today_date(reference, format)
        }
        PromptDateDefaultKind::Tomorrow => date::resolve_tomorrow_date(reference, format),
        PromptDateDefaultKind::Yesterday => date::resolve_yesterday_date(reference, format),
        PromptDateDefaultKind::BeginningOfWeek => {
            date::resolve_beginning_of_week_date(reference, format)
        }
        PromptDateDefaultKind::EndOfWeek => date::resolve_end_of_week_date(reference, format),
    })
}

/// Projects the occurrence into the widget's 12/24-hour token conventions.
fn time_value(format: &str, instant: &glib::DateTime) -> String {
    let hour = instant.hour();
    let hour12 = time::time_format_uses_12_hour(format);
    time::format_time(
        time::SelectedTime {
            hour: if hour12 { (hour + 11) % 12 + 1 } else { hour },
            minute: instant.minute(),
            second: instant.second(),
            is_pm: hour >= 12,
        },
        format,
    )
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
        PromptDataType::Date(config) => date::parse_date_with_format(value, &config.date_format).map(|_| ())?,
        PromptDataType::Time(config) => {
            time::parse_time_with_format(value, &config.time_format)?;
        }
        PromptDataType::DateTime(config) => {
            let parts = crate::prompt_validation::split_date_time_format(&config.date_time_format)?;
            // The time portion can contain separators, so split using the date
            // parser rather than assuming a fixed-width date or first space.
            let valid = value.char_indices().any(|(index, _)| {
                value[index..]
                    .strip_prefix(&parts.separator)
                    .is_some_and(|rest| {
                        date::parse_date_with_format(&value[..index], &parts.date_format).is_ok()
                            && time::parse_time_with_format(rest, &parts.time_format).is_ok()
                    })
            });
            if !valid {
                return Err("Date/time value does not match the configured format.".into());
            }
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
