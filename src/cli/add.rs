use std::env::current_dir;

use crate::{
    api::{
        cargo_toml::{Bin, CargoToml, Package},
        config::{Config, Contest},
        http::{build_client, get_html},
        read_html::{divide_page_by_task, get_contest_title, get_tasks, read_sample_testcases},
        testcase::TestCase,
    },
    ensure,
};
use anyhow::{Context, Result};
use dir_structure::prelude::*;
use dir_structure_tools::dir_children::DirChildren;
use hooq::hooq;
use reqwest::Url;
use tokio::fs;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

#[derive(Debug, clap::Args)]
pub struct Add {
    contest: String,
}

#[derive(dir_structure::DirStructure)]
struct ContestDir {
    #[dir_structure(path = "Cargo.toml")]
    cargo_toml: String,
    #[dir_structure(path = "contest.json")]
    contest_data: String,

    #[dir_structure(path = "src/bin")]
    bin: DirChildren<String>,
    #[dir_structure(path = "testcases")]
    testcases: DirChildren<String>,
}

#[hooq(anyhow)]
impl Add {
    pub async fn add(&self) -> Result<()> {
        let (root_dir, config) = Config::read(&current_dir()?)?;
        let client = build_client()?;

        let contest_dir = root_dir.join(&self.contest);
        ensure!(
            !contest_dir.join("contest.json").exists(),
            "contest.json is already exists."
        );

        let tasks_page_url = Url::parse(&format!(
            "https://atcoder.jp/contests/{}/tasks?lang=ja",
            self.contest
        ))?;
        let tasks_page = get_html(&client, tasks_page_url).await?;
        let contest_title = get_contest_title(&tasks_page)?;
        let tasks = get_tasks(&tasks_page)?;

        let tasks_print_page_url = Url::parse(&format!(
            "https://atcoder.jp/contests/{}/tasks_print?lang=ja",
            self.contest
        ))?;
        let tasks_print_page = get_html(&client, tasks_print_page_url).await?;
        let task_pages = divide_page_by_task(&tasks_print_page);

        ensure!(
            task_pages.len() == tasks.len(),
            "number of task pages and tasks table did not match"
        );

        let template_file_path = root_dir.join(&config.template.path);
        let template_file_text = fs::read_to_string(&template_file_path).await?;

        let mut bin = DirChildren::new();
        let mut testcases = DirChildren::new();
        let mut cargo_toml_bin = Vec::new();
        for (task, page) in tasks.iter().zip(task_pages) {
            let (sample_inputs, sample_outputs) = read_sample_testcases(page)?;
            let sample_testcases: Vec<_> = sample_inputs
                .into_iter()
                .zip(sample_outputs)
                .enumerate()
                .map(|(i, (input, output))| TestCase {
                    name: format!("sample{}", i + 1),
                    input,
                    output,
                })
                .collect();
            let yaml = serde_saphyr::to_string(&sample_testcases)?;

            bin.push(format!("{}.rs", task.alias), template_file_text.clone());
            testcases.push(format!("{}.yaml", task.alias), yaml);
            cargo_toml_bin.push(Bin {
                name: task.name.clone(),
                path: format!("src/bin/{}.rs", task.alias),
            });
        }

        let cargo_toml = CargoToml {
            package: Package {
                name: self.contest.clone(),
                version: "0.1.0".to_owned(),
                edition: config.template.edition.clone(),
            },
            bin: cargo_toml_bin,
        };
        let mut cargo_toml = toml::to_string(&cargo_toml)?;
        cargo_toml.push_str("\n[dependencies]\n");
        cargo_toml.push_str(&config.template.dependencies);

        let contest_data = Contest {
            name: self.contest.clone(),
            title: contest_title.clone(),
            tasks,
        };
        ContestDir {
            cargo_toml,
            contest_data: serde_json::to_string_pretty(&contest_data)?,
            bin,
            testcases,
        }
        .write(&contest_dir)?;

        let workspace_cargo_toml_path = root_dir.join("Cargo.toml");

        let workspace_cargo_toml = fs::read_to_string(&workspace_cargo_toml_path).await?;
        let mut workspace_cargo_toml: DocumentMut = workspace_cargo_toml.parse()?;

        let workspace_members = workspace_cargo_toml
            .entry("workspace")
            .or_insert(Item::Table(Table::new()))
            .as_table_mut()?
            .entry("members")
            .or_insert(Item::Value(Value::Array(Array::new())))
            .as_array_mut()?;
        if workspace_members
            .iter()
            .all(|member| member.as_str().is_none_or(|member| member != self.contest))
        {
            workspace_members.push(&self.contest);
        }

        fs::write(&workspace_cargo_toml_path, workspace_cargo_toml.to_string()).await?;

        println!("added contest `{contest_title}`");

        Ok(())
    }
}
