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

mod cybercamp;

define_parsers! {
    CyberCamp => cybercamp,
}
