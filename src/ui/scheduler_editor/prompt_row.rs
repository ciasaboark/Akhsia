//! Scheduled prompt rules reuse the same constrained inputs and pickers as interactive reports.
use crate::scheduler::configuration::PromptRule;
use crate::state::{PromptDataType, ReportPrompt};
use crate::ui::blueprint::prompt_dialog::*;
use adw::prelude::*;
use relm4::gtk;

/// Keeps typed input state alive and records automatic rules independently of displayed defaults.
pub(super) struct PromptRow {
    pub(super) name: String,
    input: PromptWidgetWrapper,
    automatic: gtk::CheckButton,
}

#[cfg(test)]
mod tests {
    use super::*;
    /// All normal input types must restore their fixed values, especially non-first picklist items.
    #[gtk::test]
    fn typed_controls_restore_values_and_keep_automatic_rules() {
        adw::init().unwrap();
        let parent = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let cases = vec![
            (PromptDataType::String(Default::default()), "Zoë"),
            (PromptDataType::Number(Default::default()), "12.5"),
            (PromptDataType::Date(Default::default()), "2024-02-29"),
            (PromptDataType::Time(Default::default()), "14:15:16"),
            (
                PromptDataType::DateTime(Default::default()),
                "2024-02-29 14:15:16",
            ),
            (
                PromptDataType::PredefinedValues(crate::state::PromptPredefinedValuesConfig {
                    values: vec!["First".into(), "Second".into()],
                }),
                "Second",
            ),
        ];
        for (data_type, value) in cases {
            let temporal = matches!(
                data_type,
                PromptDataType::Date(_) | PromptDataType::Time(_) | PromptDataType::DateTime(_)
            );
            let prompt = ReportPrompt {
                variable_name: "example".into(),
                prompt_message: "Example".into(),
                help_text: Some("Help text".into()),
                data_type,
            };
            let row = PromptRow::new(&parent, &prompt, Some(&PromptRule::Fixed(value.into())));
            assert!(
                matches!(row.rule(),PromptRule::Fixed(actual) if actual==value),
                "Typed widget must restore its saved value: {value}"
            );
            // A displayed date/time is just a preview for automatic rules. It
            // must never replace Automatic with today's fixed timestamp on Save.
            if temporal {
                let row = PromptRow::new(&parent, &prompt, Some(&PromptRule::Automatic));
                assert!(matches!(row.rule(), PromptRule::Automatic));
            }
        }
    }
}
impl PromptRow {
    /// Builds the normal report input, restoring fixed values without resolving automatic rules early.
    pub(super) fn new(
        parent: &gtk::Box,
        prompt: &ReportPrompt,
        saved: Option<&PromptRule>,
    ) -> Self {
        let fixed = match saved {
            Some(PromptRule::Fixed(value)) => Some(value.as_str()),
            _ => None,
        };
        let (input, widget): (PromptWidgetWrapper, gtk::Box) = match &prompt.data_type {
            PromptDataType::String(_) => {
                let input = AkhStringPromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::String(input), widget)
            }
            PromptDataType::Number(_) => {
                let input = AkhNumberPromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::Number(input), widget)
            }
            PromptDataType::Date(_) => {
                let input = AkhDatePromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::Date(input), widget)
            }
            PromptDataType::Time(_) => {
                let input = AkhTimePromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::Time(input), widget)
            }
            PromptDataType::DateTime(_) => {
                let input = AkhDateTimePromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::DateTime(input), widget)
            }
            PromptDataType::PredefinedValues(_) => {
                let input = AkhPredefinedValuesPromptInput::from_prompt(prompt, fixed);
                let widget = input.widget().clone();
                (PromptWidgetWrapper::PredefinedValues(input), widget)
            }
        };
        parent.append(&widget);
        let automatic =
            gtk::CheckButton::with_label("Automatic — resolve the date/time for each occurrence");
        automatic.set_visible(matches!(
            prompt.data_type,
            PromptDataType::Date(_) | PromptDataType::Time(_) | PromptDataType::DateTime(_)
        ));
        automatic.set_active(matches!(saved, Some(PromptRule::Automatic)));
        widget.set_sensitive(!automatic.is_active());
        automatic.connect_toggled({
            let widget = widget.downgrade();
            move |automatic| {
                if let Some(widget) = widget.upgrade() {
                    widget.set_sensitive(!automatic.is_active());
                }
            }
        });
        parent.append(&automatic);
        Self {
            name: prompt.variable_name.clone(),
            input,
            automatic,
        }
    }
    /// Reads a fixed typed value or retains the automatic rule for occurrence-time resolution.
    pub(super) fn rule(&self) -> PromptRule {
        if self.automatic.is_active() {
            PromptRule::Automatic
        } else {
            PromptRule::Fixed(self.input.value())
        }
    }
}
