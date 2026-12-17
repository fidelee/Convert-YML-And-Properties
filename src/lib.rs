mod convert;
mod maven;
mod properties;

use convert::{Options, convert};
use openidea_plugin::{
    Error, Invocation, Plugin, Position, Range, TextEdit,
    file_actions::{FileAction, FileActions, FileOperation},
    host,
    providers::{Document, Providers},
    register_plugin, text,
};

#[derive(Default)]
struct Converter;

fn options() -> Options {
    Options {
        indent: if host::setting_string("indent").as_deref() == Some("4") {
            4
        } else {
            2
        },
        infer: host::setting_bool("infer").unwrap_or(true),
        indices: host::setting_bool("indices").unwrap_or(true),
    }
}

fn destination(path: &str) -> Result<(String, bool), Error> {
    let Some((stem, ext)) = path.rsplit_once('.') else {
        return Err("请选择 .yml、.yaml 或 .properties 文件".into());
    };
    let target = match ext.to_ascii_lowercase().as_str() {
        "yml" | "yaml" => "properties",
        "properties" if host::setting_string("extension").as_deref() == Some("yaml") => "yaml",
        "properties" => "yml",
        _ => return Err("请选择 .yml、.yaml 或 .properties 文件".into()),
    };
    Ok((format!("{stem}.{target}"), target == "properties"))
}

impl Plugin for Converter {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        if id != "convert" {
            return Err(Error::Invalid(id.into()));
        }
        let path = match ctx.selected_paths().as_slice() {
            [] => ctx.editor().ok_or("请打开配置文件")?.path(),
            [p] => p.clone(),
            _ => return Err("每次请选择一个配置文件".into()),
        };
        let (dest, from_yaml) = destination(&path)?;
        let project = ctx.project().ok_or("请先打开项目")?;
        if project.exists(&dest)? {
            return Err(format!("目标文件已存在，请先移走或改名以免覆盖。{dest}").into());
        }
        let input = project.read_file(&path)?;
        let output = convert(&input, from_yaml, &options())?;
        if project.exists(&dest)? {
            return Err(format!("目标文件已存在，已停止转换。{dest}").into());
        }
        project.write_file(&dest, &output)?;
        if host::open_editor(&dest, None).is_err() {
            return Ok(Some(format!("已生成文件，请手动打开 {dest}")));
        }
        Ok(Some(format!("转换完成，已保留原文件并生成 {dest}")))
    }
}

impl Providers for Converter {}
impl FileActions for Converter {
    fn file_actions(&mut self, doc: &Document, _selection: Range) -> Vec<FileAction> {
        let Ok((dest, _)) = destination(&doc.path) else {
            return Vec::new();
        };
        let name = dest.rsplit(['/', '\\']).next().unwrap_or(&dest);
        vec![FileAction {
            title: format!("转换并重命名为 {name}（可撤销）"),
            kind: Some("refactor.rewrite".into()),
            data: Some("convert".into()),
            ..Default::default()
        }]
    }
    fn resolve_file_action(
        &mut self,
        doc: &Document,
        action: FileAction,
    ) -> Result<FileAction, Error> {
        if action.data.as_deref() != Some("convert") {
            return Err(Error::Invalid("未知转换操作".into()));
        }
        let (dest, from_yaml) = destination(&doc.path)?;
        let output = convert(&doc.text, from_yaml, &options())?;
        if !host::confirm(
            "转换并重命名",
            &format!(
                "将替换当前文件内容并改名为 {dest}。注释和原格式会丢失，类型可能变化。可通过撤销恢复。是否继续？"
            ),
        )? {
            return Err(Error::Cancelled);
        }
        let edit = TextEdit {
            range: Range::new(
                Position::new(0, 0),
                text::position(&doc.text, doc.text.len()),
            ),
            text: output,
        };
        Ok(FileAction {
            operations: vec![FileOperation::Rename {
                from: doc.path.clone(),
                to: dest.clone(),
            }],
            edits: vec![(dest.clone(), vec![edit])],
            open: Some(dest),
            data: None,
            ..action
        })
    }
}

register_plugin!(Converter, providers, file_actions);

#[cfg(test)]
mod tests;
