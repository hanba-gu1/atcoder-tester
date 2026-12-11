use anyhow::Result;
use hooq::hooq;
use scraper::{Element, ElementRef, Html};

use crate::api::config::Task;

macro_rules! lazy_selector {
    ($selector:expr) => {{
        static S: ::std::sync::LazyLock<::scraper::Selector> =
            ::std::sync::LazyLock::new(|| ::scraper::Selector::parse($selector).unwrap());
        &S
    }};
}

#[hooq(anyhow)]
pub fn get_contest_title(html: &Html) -> Result<String> {
    let contest_title_selector = lazy_selector!(".contest-title");

    let contest_title = html
        .select(contest_title_selector)
        .next()
        .map(|elem| elem.text().collect::<String>().trim().to_string())?;

    Ok(contest_title)
}

#[hooq(anyhow)]
pub fn get_tasks(html: &Html) -> Result<Vec<Task>> {
    let tr_selector = lazy_selector!("tr");
    let a_selector = lazy_selector!("a");

    let mut tasks = Vec::new();

    for tr_elem in html.select(tr_selector) {
        let a_elems: Vec<_> = tr_elem.select(a_selector).take(2).collect();
        if let Some(&[a0, a1]) = a_elems.as_array()
            && let Some(href) = a0.attr("href")
        {
            let alias = a0.text().collect::<String>().to_ascii_lowercase();
            let name = href
                .trim_end_matches('/')
                .split('/')
                .next_back()?
                .to_string();
            let title = a1.text().collect::<String>().to_string();
            tasks.push(Task { alias, name, title });
        }
    }

    Ok(tasks)
}

pub fn divide_page_by_task(html: &Html) -> Vec<ElementRef<'_>> {
    let h2_selector = lazy_selector!(".h2");

    html.select(h2_selector)
        .filter_map(|h2| h2.parent_element())
        .collect()
}

#[hooq(anyhow)]
pub fn read_sample_testcases(elem: ElementRef<'_>) -> Result<(Vec<String>, Vec<String>)> {
    let mut sample_inputs = Vec::new();
    let mut sample_outputs = Vec::new();

    let section_selector = lazy_selector!("section");
    let h3_selector = lazy_selector!("h3");
    let pre_selector = lazy_selector!("pre");

    for section_elem in elem.select(section_selector) {
        let Some(h3_elem) = section_elem.select(h3_selector).next() else {
            continue;
        };
        let h3_text: String = h3_elem.text().collect();
        let h3_text = h3_text.trim_start();
        if h3_text.starts_with("入力例")
            && let Some(pre_elem) = section_elem.select(pre_selector).next()
        {
            let pre_text: String = pre_elem.text().collect();
            sample_inputs.push(pre_text);
        } else if h3_text.starts_with("出力例")
            && let Some(pre_elem) = section_elem.select(pre_selector).next()
        {
            let pre_text: String = pre_elem.text().collect();
            sample_outputs.push(pre_text);
        }
    }

    Ok((sample_inputs, sample_outputs))
}

// pub fn read_all_tasks_sample_testcases(html: &Html) -> {

// }

#[hooq(anyhow)]
pub async fn get_csrf_token(html: &Html) -> Result<String> {
    let csrf_selector = lazy_selector!("input[name=csrf_token]");

    let csrf_token = html
        .select(csrf_selector)
        .next()
        .context("could not find csrf_token")?
        .attr("value")?
        .to_string();

    Ok(csrf_token)
}
