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
                client: std::sync::Arc<reqwest::Client>,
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
        .replace('\u{ad}', "")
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

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Arc};

    use futures::future::try_join_all;

    use super::*;

    #[tokio::test]
    async fn get_all_events() -> anyhow::Result<()> {
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:152.0) Gecko/20100101 Firefox/152.0")
            .build()?;

        let client = Arc::new(client);

        let binding = Parser::all();
        let parsers = binding
            .iter()
            .filter(|x| x.tag() != baumantech::TAG) // потому что с Баумантех не проходит CI/CD на Github
            .map(|x|{
                let f = async |x: &Parser, client: Arc<reqwest::Client>| -> anyhow::Result<(String, Vec<crate::event::Event>)>{
                    Ok((x.tag().to_string(), x.parse(client).await?))
                };
                f(x, client.clone())
            });

        let results: HashMap<String, Vec<_>> = try_join_all(parsers)
            .await?
            .into_iter()
            .collect();

        println!("{:#?}", results);

        Ok(())
    }
}
