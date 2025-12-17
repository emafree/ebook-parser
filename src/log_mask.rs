macro_rules! auto_csv_struct {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $(pub $field:ident: bool),* $(,)?
        }
    ) => {
        $(#[$meta])*
        pub struct $name {
            $(pub $field: bool),*
        }
        
        impl ToCsv for $name {
            fn csv_header() -> String {
                vec![$(stringify!($field)),*].join(";")
            }
            
            fn to_csv_row(&self) -> String {
                vec![$(format!("{}", self.$field as u8)),*].join(";")
            }
            
            fn to_csv_row_verbose(&self) -> String {
                vec![$(format!("{}", self.$field)),*].join(";")
            }
        }
    };
}

#[allow(dead_code)]
pub trait ToCsv {
    fn csv_header() -> String;
    fn to_csv_row(&self) -> String;
    fn to_csv_row_verbose(&self) -> String;
}

auto_csv_struct! {
    #[derive(Debug, Default, Clone)] // Gli attributi vengono catturati dalla macro
    pub struct LogMask {
        pub open_ok: bool,
        pub remove_translator: bool,
        pub toc_dots: bool,
        pub antology1: bool,
        pub antology2: bool,
        pub antology3: bool,
        pub antology4: bool,
        pub autore_titolo: bool,
        pub third_row_too_far: bool,
        pub third_row_match1: bool,
        pub third_row_match2: bool,
        pub chapters_toc: bool,
        pub is_novel: bool,
        pub toc_just_1: bool,
        pub h_titles_ok: bool,
        pub h_titles_not_clean: bool,
        pub index_present: bool,
    }
}
