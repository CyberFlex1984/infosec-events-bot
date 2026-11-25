use jiff::civil::DateTime;

macro_rules! define_parsers {
    ($($variant:ident => $module:ident),+ $(,)?) => {
        #[allow(non_camel_case_types)]
        #[derive(Debug, Clone, Copy)]
        pub enum Parser {
            $($variant),+
        }

        impl Parser {
            pub fn all() -> Vec<Self> {
                vec![$(Self::$variant),+]
            }

            pub fn name(&self) -> &'static str {
                match self {
                    $(Self::$variant => $module::NAME),+
                }
            }

            pub fn tag(&self) -> &'static str {
                match self {
                    $(Self::$variant => $module::TAG),+
                }
            }

            pub async fn parse(
                &self,
                client: &reqwest::Client,
            ) -> anyhow::Result<Vec<crate::event::Event>> {
                match self {
                    $(Self::$variant => $module::parse(client).await),+
                }
            }
        }
    };
}

fn clean_html_text(value: &str) -> String {
    html_escape::decode_html_entities(value)
        .replace('\u{00A0}', " ")
        .replace('\u{2011}', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_local_datetime(value: &str) -> anyhow::Result<DateTime> {
    value
        .strip_suffix('Z')
        .unwrap_or(value)
        .parse::<DateTime>()
        .map_err(Into::into)
}

mod baumantech;
mod bizone;
mod cybercamp;
mod kaspersky;
mod positive;

define_parsers! {
    CyberCamp => cybercamp,
    BiZone => bizone,
    Baumantech => baumantech,
    Kaspersky => kaspersky,
    PositiveTechnologies => positive,
}
