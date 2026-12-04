use crate::{
    codex_cli::{cli_search_directories, CliError, CliExtraction, CliInfo, CliTestResult},
    model_api::{unfenced_json, ApiUsage},
};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{Seek, Write},
    path::Path,
    process::Command,
};

fn command(path: &str) -> Result<Command, String> {
    let path = Path::new(path);
    if !path.is_absolute() || !path.is_file() {
        return Err("请选择已安装的 Antigravity CLI 程序（agy）".into());
    }
    #[cfg(windows)]
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("exe"))
    {
        return Err("请选择 Antigravity CLI 的 agy.exe".into());
    }
    Ok(Command::new(path))
}

pub fn inspect(path: &str) -> Result<CliInfo, String> {
    let output = command(path)?
        .arg("--version")
        .output()
        .map_err(|e| e.to_string())?;
    let version = String::from_utf8_lossy(&output.stdout);
    let version = version.trim();
    if !output.status.success() || semver::Version::parse(version).is_err() {
        return Err("无法读取 Antigravity CLI 版本".into());
    }
    let output = command(path)?
        .arg("--help")
        .output()
        .map_err(|e| e.to_string())?;
    let help = String::from_utf8_lossy(if output.stdout.is_empty() {
        &output.stderr
    } else {
        &output.stdout
    });
    if !output.status.success()
        || ![
            "--input-format",
            "--print-timeout",
            "--settings",
            "--disable-slash-commands",
        ]
        .iter()
        .all(|flag| help.contains(flag))
    {
        return Err("所选程序不支持 Antigravity CLI 的非交互归档，请更新 agy".into());
    }
    Ok(CliInfo {
        path: path.into(),
        version: format!("Antigravity CLI {version}"),
        login_status: "使用 Antigravity CLI 当前登录账号".into(),
    })
}

pub fn scan() -> Vec<CliInfo> {
    let name = if cfg!(windows) { "agy.exe" } else { "agy" };
    let mut seen = HashSet::new();
    cli_search_directories()
        .into_iter()
        .map(|dir| dir.join(name))
        .filter(|path| path.is_file())
        .filter(|path| {
            path.canonicalize()
                .is_ok_and(|canonical| seen.insert(canonical))
        })
        .filter_map(|path| inspect(path.to_str()?).ok())
        .collect()
}

pub fn models(path: &str) -> Result<Vec<String>, String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let output = command(path)?
        .current_dir(temp.path())
        .arg("models")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Antigravity CLI 无法列出模型，请检查账号登录和网络".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(id, _)| id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect())
}

pub fn extract(path: &str, model: &str, prompt: &str) -> Result<CliExtraction, CliError> {
    let temp = tempfile::Builder::new()
        .prefix("knowtrace-agy-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let mut input = tempfile::tempfile_in(temp.path()).map_err(|e| e.to_string())?;
    let message = json!({"event": "user", "message": {"content": prompt}});
    writeln!(input, "{message}")
        .and_then(|_| input.rewind())
        .map_err(|e| e.to_string())?;
    let settings = json!({"permissions": {"deny": [
        "command(*)", "read_file(*)", "write_file(*)", "read_url(*)", "execute_url(*)", "mcp(*)"
    ]}});
    let mut process = command(path)?;
    process
        .current_dir(temp.path())
        .stdin(input)
        .args([
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--print-timeout",
            "90s",
            "--disable-slash-commands",
            "--settings",
        ])
        .arg(settings.to_string());
    if !model.trim().is_empty() {
        process.arg("--model").arg(model.trim());
    }
    let output = process.output().map_err(|e| e.to_string())?;
    let result = String::from_utf8_lossy(&output.stdout)
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|event| event["event"] == "result")
        .map(|event| event["result"].clone())
        .ok_or_else(|| "Antigravity CLI 未返回归档结果，请检查安装、登录或网络".to_owned())?;
    let usage = result["usage"]["input_tokens"]
        .as_u64()
        .zip(result["usage"]["output_tokens"].as_u64())
        .map(|(input_tokens, output_tokens)| ApiUsage {
            input_tokens,
            output_tokens,
            reported: true,
        });
    if !output.status.success() || result["status"] != "SUCCESS" {
        let detail: String = result["error"]
            .as_str()
            .unwrap_or("请检查登录与当前模型")
            .chars()
            .take(240)
            .collect();
        return Err(CliError {
            message: format!("Antigravity CLI 归档失败：{detail}"),
            usage,
        });
    }
    let content = result["response"]
        .as_str()
        .map(|text| unfenced_json(text).to_owned())
        .ok_or_else(|| CliError {
            message: "Antigravity CLI 未返回文本".into(),
            usage: usage.clone(),
        })?;
    Ok(CliExtraction {
        content,
        usage,
        #[cfg(test)]
        usage_event: Some(result),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an installed Antigravity CLI and a logged-in account"]
    fn official_antigravity_cli_headless() {
        let path = std::env::var("KNOWTRACE_TEST_AGY").unwrap();
        assert!(inspect(&path)
            .unwrap()
            .version
            .starts_with("Antigravity CLI "));
        let models = models(&path).unwrap();
        let result = test(
            &path,
            models
                .first()
                .expect("the account must have an available model"),
        );
        assert!(result.success, "{}", result.message);
        assert!(result
            .usage
            .is_some_and(|usage| usage.reported && usage.input_tokens > 0));
    }
}

pub fn test(path: &str, model: &str) -> CliTestResult {
    match extract(path, model, "只输出 JSON 对象：{\"memories\":[]}") {
        Ok(result) => {
            let success = serde_json::from_str::<Value>(&result.content)
                .is_ok_and(|value| value["memories"].is_array());
            let message = if success {
                "当前模型测试成功"
            } else {
                "CLI 未返回有效的 memories 数组"
            };
            CliTestResult {
                success,
                usage: result.usage,
                message: message.into(),
            }
        }
        Err(error) => CliTestResult {
            success: false,
            usage: error.usage,
            message: error.message,
        },
    }
}
