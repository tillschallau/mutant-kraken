use std::{fs, io::BufReader, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    error::{MutantKrakenError, Result},
    mutation_tool::{
        numeric_literal::{default_scale_percents, LiteralOffByOneMode},
        MutationOperators,
    },
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, Eq, Clone)]
pub struct MutantKrakenConfig {
    pub general: GeneralConfig,
    pub ignore: IgnoreConfig,
    pub threading: ThreadingConfig,
    pub output: OutputConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub struct GeneralConfig {
    /// The time in seconds to wait for the mutation tool to finish
    /// before killing the process
    pub timeout: Option<u64>,

    #[serde(default)]
    pub operators: Vec<MutationOperators>,

    /// Percentages p of `LiteralScaleOperator`: every numeric literal is multiplied by
    /// (1 - p/100) and by (1 + p/100)
    #[serde(default = "default_scale_percents")]
    pub literal_scale_percents: Vec<u32>,

    /// How `LiteralOffByOneOperator` changes floating-point literals
    #[serde(default)]
    pub literal_off_by_one_mode: LiteralOffByOneMode,
}

impl Default for GeneralConfig {
    /// Set Default timeout of 5 minutes
    fn default() -> Self {
        use MutationOperators::*;
        Self {
            timeout: None,
            operators: vec![
                ArithmeticReplacementOperator,
                UnaryRemovalOperator,
                LogicalReplacementOperator,
                RelationalReplacementOperator,
                AssignmentReplacementOperator,
                UnaryReplacementOperator,
                NotNullAssertionOperator,
                ElvisRemoveOperator,
                ElvisLiteralChangeOperator,
                LiteralChangeOperator,
                ExceptionChangeOperator,
                WhenRemoveBranchOperator,
                RemoveLabelOperator,
                FunctionalBinaryReplacementOperator,
                FunctionalReplacementOperator,
            ],
            literal_scale_percents: default_scale_percents(),
            literal_off_by_one_mode: LiteralOffByOneMode::default(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub struct LoggingConfig {
    pub log_level: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub struct IgnoreConfig {
    pub ignore_files: Vec<String>,
    pub ignore_directories: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub struct ThreadingConfig {
    pub max_threads: usize,
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, Eq, Clone)]
pub struct OutputConfig {
    pub display_end_table: bool,
}

impl MutantKrakenConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads `mutantkraken.config.json` from `path`. A missing file gives the default config. A
    /// file that cannot be parsed, for example because it names an unknown operator, is an error:
    /// falling back to the defaults would silently run all default operators instead.
    pub fn load_config<P: AsRef<Path>>(path: P) -> Result<Self> {
        let mut config = match fs::File::open(path.as_ref().join("mutantkraken.config.json")) {
            Ok(file) => serde_json::from_reader(BufReader::new(file)).map_err(|e| {
                MutantKrakenError::Error(format!("Could not parse mutantkraken.config.json: {}", e))
            })?,
            Err(_) => {
                println!("[WARNING] ⚠️  Could not find mutantkraken.config.json file in root directory, using default config.");
                Self::default()
            }
        };

        if config.general.operators.is_empty() {
            println!("[WARNING] ⚠️  No mutation operators specified in config file, using default operators.");
            config.general.operators = GeneralConfig::default().operators;
        }

        Ok(config)
    }
}

impl Default for IgnoreConfig {
    fn default() -> Self {
        Self {
            ignore_files: vec![
                r#"^.*Test\.[^.]*$"#.to_string(), // Ignore all files that end with Test.*
            ],
            ignore_directories: vec![
                "dist".into(),
                "build".into(),
                "bin".into(),
                ".gradle".into(),
                ".idea".into(),
                "gradle".into(),
            ],
        }
    }
}

impl Default for ThreadingConfig {
    fn default() -> Self {
        Self { max_threads: 30 }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            log_level: "info".into(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{env::temp_dir, fs::File, io::Write};
    use MutationOperators::*;
    #[test]
    fn test_default_general_config() {
        let default_general = GeneralConfig::default();
        assert_eq!(default_general.timeout, None);
        assert_eq!(
            default_general.operators,
            vec![
                ArithmeticReplacementOperator,
                UnaryRemovalOperator,
                LogicalReplacementOperator,
                RelationalReplacementOperator,
                AssignmentReplacementOperator,
                UnaryReplacementOperator,
                NotNullAssertionOperator,
                ElvisRemoveOperator,
                ElvisLiteralChangeOperator,
                LiteralChangeOperator,
                ExceptionChangeOperator,
                WhenRemoveBranchOperator,
                RemoveLabelOperator,
                FunctionalBinaryReplacementOperator,
                FunctionalReplacementOperator,
            ]
        );
    }

    #[test]
    fn test_default_ignore_config() {
        let default_ignore = IgnoreConfig::default();
        assert_eq!(default_ignore.ignore_files.len(), 1);
        assert_eq!(default_ignore.ignore_directories.len(), 6);
    }

    #[test]
    fn test_default_threading_config() {
        let default_threading = ThreadingConfig::default();
        assert_eq!(default_threading.max_threads, 30);
    }

    #[test]
    fn test_default_logging_config() {
        let default_logging = LoggingConfig::default();
        assert_eq!(default_logging.log_level, "info");
    }

    #[test]
    fn test_default_output_config() {
        let default_output = OutputConfig::default();
        assert_eq!(default_output.display_end_table, false);
    }

    #[test]
    fn test_new_mutantkraken_config() {
        let config = MutantKrakenConfig::new();
        assert_eq!(config.general.timeout, None);
        assert_eq!(
            config.general.operators,
            vec![
                ArithmeticReplacementOperator,
                UnaryRemovalOperator,
                LogicalReplacementOperator,
                RelationalReplacementOperator,
                AssignmentReplacementOperator,
                UnaryReplacementOperator,
                NotNullAssertionOperator,
                ElvisRemoveOperator,
                ElvisLiteralChangeOperator,
                LiteralChangeOperator,
                ExceptionChangeOperator,
                WhenRemoveBranchOperator,
                RemoveLabelOperator,
                FunctionalBinaryReplacementOperator,
                FunctionalReplacementOperator,
            ]
        );
        assert_eq!(config.ignore.ignore_files.len(), 1);
        assert_eq!(config.ignore.ignore_directories.len(), 6);
        assert_eq!(config.threading.max_threads, 30);
        assert_eq!(config.output.display_end_table, false);
        assert_eq!(config.logging.log_level, "info");
    }

    #[test]
    fn test_load_config_from_valid_file() {
        let temp_dir = temp_dir();
        let file_path = temp_dir.join("mutantkraken.config.json");
        let mut file = File::create(file_path).expect("Failed to create temporary file");

        // Create a valid JSON content
        let config = MutantKrakenConfig {
            general: GeneralConfig {
                timeout: Some(10),
                operators: vec![
                    MutationOperators::UnaryRemovalOperator,
                    MutationOperators::AssignmentReplacementOperator,
                ],
                ..Default::default()
            },
            ignore: IgnoreConfig {
                ignore_files: vec!["file1".into(), "file2".into()],
                ignore_directories: vec!["dir1".into(), "dir2".into()],
            },
            threading: ThreadingConfig { max_threads: 42 },
            output: OutputConfig {
                display_end_table: true,
            },
            logging: LoggingConfig {
                log_level: "debug".into(),
            },
        };

        let config_json = serde_json::to_string_pretty(&config).unwrap();
        file.write_all(config_json.as_bytes())
            .expect("Failed to write to temporary file");

        let config = MutantKrakenConfig::load_config(temp_dir).unwrap();
        assert_eq!(config.general.timeout, Some(10));
        assert_eq!(
            config.general.operators,
            vec![
                MutationOperators::UnaryRemovalOperator,
                MutationOperators::AssignmentReplacementOperator
            ]
        );
        assert_eq!(config.ignore.ignore_files, vec!["file1", "file2"]);
        assert_eq!(config.ignore.ignore_directories, vec!["dir1", "dir2"]);
        assert_eq!(config.threading.max_threads, 42);
        assert_eq!(config.output.display_end_table, true);
        assert_eq!(config.logging.log_level, "debug");
    }

    #[test]
    fn test_load_config_from_invalid_file() {
        // Create an invalid JSON content
        let temp_dir = temp_dir().join("invalid_config");
        // Create the temporary directory
        fs::create_dir_all(&temp_dir).expect("Failed to create temporary directory");
        // Create the temporary file
        let file_path = temp_dir.join("mutantkraken.config.json");
        let mut file = File::create(file_path).expect("Failed to create temporary file");

        let invalid_json_content = r#"
            {
                "general": {
                    "timeout": "invalid_timeout_value"
                }
            }
        "#;

        writeln!(file, "{}", invalid_json_content).expect("Failed to write to temporary file");
        let error = MutantKrakenConfig::load_config(temp_dir).unwrap_err();
        assert!(error
            .to_string()
            .contains("Could not parse mutantkraken.config.json"));
    }

    #[test]
    fn test_load_config_with_an_unknown_operator_fails() {
        let temp_dir = temp_dir().join("unknown_operator_config");
        fs::create_dir_all(&temp_dir).expect("Failed to create temporary directory");
        let mut config_json = serde_json::to_value(MutantKrakenConfig::default()).unwrap();
        config_json["general"]["operators"] = serde_json::json!(["NoSuchOperator"]);
        fs::write(
            temp_dir.join("mutantkraken.config.json"),
            config_json.to_string(),
        )
        .expect("Failed to write to temporary file");

        let error = MutantKrakenConfig::load_config(temp_dir).unwrap_err();
        assert!(error.to_string().contains("NoSuchOperator"));
    }

    #[test]
    fn test_literal_settings_default_when_absent_and_parse_when_given() {
        let without: GeneralConfig = serde_json::from_str(r#"{ "operators": [] }"#).unwrap();
        assert_eq!(without.literal_scale_percents, vec![10]);
        assert_eq!(
            without.literal_off_by_one_mode,
            LiteralOffByOneMode::LastDigit
        );

        let with: GeneralConfig = serde_json::from_str(
            r#"{
                "operators": ["LiteralOffByOneOperator", "LiteralScaleOperator"],
                "literal_scale_percents": [5, 20],
                "literal_off_by_one_mode": "Unit"
            }"#,
        )
        .unwrap();
        assert_eq!(
            with.operators,
            vec![
                MutationOperators::LiteralOffByOneOperator,
                MutationOperators::LiteralScaleOperator
            ]
        );
        assert_eq!(with.literal_scale_percents, vec![5, 20]);
        assert_eq!(with.literal_off_by_one_mode, LiteralOffByOneMode::Unit);
    }

    #[test]
    fn test_load_config_from_missing_file() {
        // Create a temp directory
        let temp_dir = temp_dir().join("missing_config");
        // Create the temp directory
        fs::create_dir_all(&temp_dir).expect("Failed to create temporary directory");
        // Test loading config from a missing file
        let config = MutantKrakenConfig::load_config(temp_dir).unwrap();
        // Since the file is missing, it should fall back to default values
        assert_eq!(config.general.timeout, None);
        assert_eq!(
            config.general.operators,
            vec![
                ArithmeticReplacementOperator,
                UnaryRemovalOperator,
                LogicalReplacementOperator,
                RelationalReplacementOperator,
                AssignmentReplacementOperator,
                UnaryReplacementOperator,
                NotNullAssertionOperator,
                ElvisRemoveOperator,
                ElvisLiteralChangeOperator,
                LiteralChangeOperator,
                ExceptionChangeOperator,
                WhenRemoveBranchOperator,
                RemoveLabelOperator,
                FunctionalBinaryReplacementOperator,
                FunctionalReplacementOperator,
            ]
        );
    }
}
