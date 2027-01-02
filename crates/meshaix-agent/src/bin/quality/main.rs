//! Sends the fixed requests of SPEC.md to a model, and keeps what it builds to measure it.

mod options;
mod report;
mod requests;

use std::env;
use std::error::Error;
use std::fs;
use std::future::pending;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use meshaix_agent::{
    Client, Connection, Ending, Event, Memory, definitions, one_line, run_request,
};
use meshaix_project::save_project;
use meshaix_scene::SceneQueue;
use options::{Options, read_options};
use report::{Outcome, write_report};
use requests::{Request, open_example};
use serde_json::{Value, json};

const KEY_VARIABLE: &str = "MESHAIX_API_KEY";
const USAGE: &str = "\
Usage: quality --address <URL> --model <name> [options]

The key goes in the MESHAIX_API_KEY environment variable, never in an option.

  --reasoning <level>  How much it thinks: none, low, high or max. DeepSeek knows it
  --request <id>       Only this request. It can be repeated
  --language <es|en>   Language of the requests, es by default
  --max-tokens <n>     Tokens that one request can use, 200000 by default
  --max-steps <n>      Answers that one request can use, 20 by default
  --output <folder>    Where the results go, quality-results by default";

fn main() -> ExitCode {
    let arguments: Vec<String> = match env::args_os().skip(1).map(|a| a.into_string()).collect() {
        Ok(arguments) => arguments,
        Err(_) => return refuse("the options must be normal text"),
    };
    if arguments.iter().any(|argument| argument == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let options = match read_options(arguments.into_iter()) {
        Ok(options) => options,
        Err(problem) => return refuse(&problem),
    };
    match measure(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {}", one_line(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

fn refuse(problem: &str) -> ExitCode {
    eprintln!("Error: {problem}\n\n{USAGE}");
    ExitCode::FAILURE
}

fn measure(options: &Options) -> Result<(), Box<dyn Error>> {
    let key = match env::var(KEY_VARIABLE) {
        Ok(key) => Some(key.trim().to_owned()),
        Err(env::VarError::NotPresent) => None,
        Err(env::VarError::NotUnicode(_)) => return Err("the key must be normal text".into()),
    };
    let (address, model) = (options.address.clone(), options.model.clone());
    let mut connection = Connection::new(address, model, key);
    connection.reasoning = options.reasoning;
    let client = Client::new(connection)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let folder = create_run_folder(&options.output)?;
    println!("Results in {}", folder.display());

    let mut outcomes = Vec::new();
    for request in &options.requests {
        let text = request.texts.get(options.language);
        println!("\n{}: {text}", request.id);
        let outcome = runtime.block_on(run_one(&client, request, options))?;
        print_outcome(&outcome);
        // Each one as soon as it ends, so stopping the command loses only the one in progress.
        save_outcome(&client, &folder, &outcome)?;
        let is_hopeless =
            matches!(&outcome.run.ending, Ending::Provider(error) if error.is_final());
        outcomes.push(outcome);
        let report = write_report(options, &outcomes);
        fs::write(folder.join("results.md"), client.hide_key(&report))?;
        if is_hopeless {
            return Err("the server refuses every request, so the rest were not sent".into());
        }
    }
    println!("\nDone. Open each .meshaix file and write its score in results.md");
    Ok(())
}

/// Never writes over the results of another run.
fn create_run_folder(output: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(output)?;
    let mut number = 1;
    loop {
        let folder = output.join(format!("run-{number}"));
        match fs::create_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            result => return result.map(|()| folder),
        }
    }
}

async fn run_one(
    client: &Client,
    request: &'static Request,
    options: &Options,
) -> Result<Outcome, Box<dyn Error>> {
    let queue = SceneQueue::start()?;
    if let Some(example) = &request.start {
        open_example(&queue, example, options.language).await?;
    }
    let memory = Memory::default();
    let asked = meshaix_agent::Request {
        text: request.texts.get(options.language),
        selected_part: None,
        memory: &memory,
    };
    let start = Instant::now();
    let run = run_request(client, &queue, asked, options.limits, pending(), |event| {
        let Event::Step(step) = event else { return };
        let result = step.problem.unwrap_or("done");
        println!(
            "  {}. {}: {}",
            step.number,
            one_line(step.tool),
            one_line(result)
        );
    })
    .await?;
    Ok(Outcome {
        request,
        run,
        time: start.elapsed(),
    })
}

fn print_outcome(outcome: &Outcome) {
    println!(
        "  {} ({} tokens, {} s)",
        outcome.verdict(),
        outcome.run.conversation.usage.total(),
        outcome.time.as_secs()
    );
    if !outcome.run.conversation.reply.is_empty() {
        println!(
            "  The model says: {}",
            one_line(&outcome.run.conversation.reply)
        );
    }
}

fn save_outcome(client: &Client, folder: &Path, outcome: &Outcome) -> Result<(), Box<dyn Error>> {
    let id = outcome.request.id;
    let conversation = format!("{:#}\n", describe_outcome(outcome));
    fs::write(
        folder.join(format!("{id}.json")),
        client.hide_key(&conversation),
    )?;
    if !outcome.scene().parts().is_empty() {
        let path = folder.join(format!("{id}.meshaix"));
        save_project(&outcome.scene().to_saved(), &path, None)?;
    }
    Ok(())
}

fn describe_outcome(outcome: &Outcome) -> Value {
    let run = &outcome.run.conversation;
    json!({
        "request": outcome.request.id,
        "result": outcome.verdict(),
        "reply": run.reply,
        "errors": run.problems,
        "warnings": outcome.scene().warnings(),
        "tokens": {
            "input": run.usage.input,
            "cached": run.usage.cached,
            "output": run.usage.output,
            "is_estimated": run.usage.is_estimated,
        },
        "steps": run.steps,
        "seconds": outcome.time.as_secs_f64(),
        "messages": run.messages,
        "tools": definitions(),
    })
}
