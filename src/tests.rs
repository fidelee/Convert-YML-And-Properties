use super::*;
use openidea_plugin::mock::MockHost;
use yaml_serde::Value;

fn defaults() -> Options {
    Options {
        indent: 2,
        indices: true,
        infer: true,
    }
}
fn to_yaml(input: &str) -> String {
    convert(input, false, &defaults()).unwrap()
}
fn to_properties(input: &str) -> String {
    convert(input, true, &defaults()).unwrap()
}
fn parsed(yaml: &str) -> Value {
    yaml_serde::from_str(yaml).unwrap()
}

#[test]
fn sample_files_round_trip() {
    let yaml = include_str!("../examples/yaml/application.yml");
    let props = include_str!("../examples/properties/application.properties");
    assert_eq!(to_properties(yaml), props);
    assert_eq!(parsed(&to_yaml(props)), parsed(yaml));
}
#[test]
fn flatten_arrays_null_and_multiline() {
    let s = "server:\n  port: 8080\n  hosts: [{name: 北京}, {name: 上海}]\nempty: null\ntext: |\n  a\n  b\n";
    assert_eq!(
        to_properties(s),
        "server.port=8080\nserver.hosts[0].name=北京\nserver.hosts[1].name=上海\nempty=null\ntext=a\\nb\\n\n"
    );
}
#[test]
fn reads_java_separators_comments_and_continuation() {
    let y = parsed(&to_yaml(
        "\u{feff} # ignore\\\r\n! comment\r\n a\\ b\\:c : first\\\r\n  second\r\nhello world\nflag\npath=C:\\\\Users\\\\me\n",
    ));
    assert_eq!(y["a b:c"], "firstsecond");
    assert_eq!(y["hello"], "world");
    assert_eq!(y["flag"], "");
    assert_eq!(y["path"], r"C:\Users\me");
}
#[test]
fn java_utf16_escapes() {
    let y = parsed(&to_yaml(r"\u57ce\u5e02=\u5317\u4eac\uD83D\uDE80"));
    assert_eq!(y["城市"], "北京🚀");
    for input in [r"a=\uXY00", r"a=\uD83D", r"a=\u123"] {
        assert!(
            convert(input, false, &defaults())
                .unwrap_err()
                .contains("第 1 行")
        );
    }
}
#[test]
fn key_and_value_escapes_round_trip() {
    let input = "\"# x:y=z!\": \"  hi\\tworld\\r\\n\"\n\"!\": '\\path'\n";
    let props = to_properties(input);
    assert!(props.starts_with(r"\#\ x\:y\=z\!=\  hi\tworld\r\n"));
    assert_eq!(parsed(&to_yaml(&props)), parsed(input));
}
#[test]
fn spring_documents() {
    let props = "name=dev\n#---\nname=prod\n";
    assert_eq!(to_properties("name: dev\n---\nname: prod\n"), props);
    assert_eq!(
        to_yaml(&props.replace("#---", "!---")),
        "name: dev\n---\nname: prod\n"
    );
    assert_eq!(to_yaml("x=prefix\\\n#---\n"), "x: prefix#---\n");
}
#[test]
fn nested_and_out_of_order_indices() {
    let y = parsed(&to_yaml(
        "a.1.host=two\na[0].host=one\nb[0][0]=3\nmap.[/v1.0]=ok",
    ));
    assert_eq!(y["a"][0]["host"], "one");
    assert_eq!(y["a"][1]["host"], "two");
    assert_eq!(y["b"][0][0], 3);
    assert_eq!(y["map"]["[/v1.0]"], "ok");
}
#[test]
fn paste_safe_yaml_strings() {
    for s in [
        "on",
        "True",
        "NO",
        "0001",
        "1.00",
        "-0",
        "+8",
        "2026-12-17",
        "null",
        "~",
        "[a, b]",
        "{x: 1}",
        "foo: bar",
        "a # comment",
        "#fff",
        "https://a/b?c=1",
        "${PORT:8080}",
        "a:b",
        "是",
        "🚀",
        "*alias",
        "x  ",
        ".inf",
        "",
    ] {
        let yaml = to_yaml(&format!("value={s}"));
        assert_eq!(parsed(&yaml)["value"].as_str(), Some(s), "{yaml}");
    }
}
#[test]
fn scalar_inference_and_settings() {
    let text = "a.0=true\na.1=-42\nx[0]=0.25";
    let y = parsed(&to_yaml(text));
    assert_eq!(y["a"][0], true);
    assert_eq!(y["a"][1], -42);
    assert_eq!(y["x"][0], 0.25);
    let y = convert(
        text,
        false,
        &Options {
            indent: 2,
            indices: false,
            infer: false,
        },
    )
    .unwrap();
    assert!(y.contains("\n  \"0\": \"true\""));
    assert_eq!(parsed(&y)["a"]["1"], "-42");
    assert_eq!(parsed(&y)["x"][0], "0.25");
}
#[test]
fn malformed_yaml_rejected() {
    for s in [
        "",
        "# comment",
        "---",
        "a: [",
        "a: {}",
        "a: []",
        "- a",
        "a: 1\na: 2",
        "a.b: 1\na: {b: 2}",
        "a: !custom abc",
        "a: *missing",
    ] {
        assert!(convert(s, true, &defaults()).is_err(), "{s}");
    }
}
#[test]
fn properties_conflicts_and_limits() {
    for s in [
        "# comment",
        "=x",
        "a..b=x",
        "a=1\na=2",
        "a=1\na.b=x",
        "a.b=x\na=1",
        "a[0]=0\na.name=x",
        "a.0=a\na[0]=b",
        "a[1]=x",
        "a[999999999999]=x",
    ] {
        assert!(convert(s, false, &defaults()).is_err(), "{s}");
    }
    assert!(convert(&"a.".repeat(66), false, &defaults()).is_err());
    assert!(convert(&"a".repeat(1024 * 1024 + 1), true, &defaults()).is_err());
}

fn setup() -> MockHost {
    MockHost::install().with_capabilities(&["project.read", "project.write"])
}
#[test]
fn tree_selection_takes_priority() {
    let h = setup();
    h.open_editor("/project/other.yml", "yaml", "other: true", &[]);
    h.add_file("conf/test.local.YAML", "port: 8080");
    h.select_paths(&["/project/conf/test.local.YAML"]);
    let ctx = h.invocation();
    Converter.run_command("convert", &ctx, None).unwrap();
    let p = ctx.project().unwrap();
    assert_eq!(
        p.read_file("conf/test.local.properties").unwrap(),
        "port=8080\n"
    );
    assert_eq!(p.read_file("conf/test.local.YAML").unwrap(), "port: 8080");
    assert!(!p.exists("other.properties").unwrap());
}
#[test]
fn editor_uses_current_buffer_and_settings() {
    let h = setup();
    h.add_file("app.properties", "a.b=1");
    h.open_editor("/project/app.properties", "properties", "a.b=2", &[]);
    h.set_setting("extension", r#""yaml""#);
    h.set_setting("indent", r#""4""#);
    h.set_setting("infer", "false");
    let ctx = h.invocation();
    Converter.run_command("convert", &ctx, None).unwrap();
    assert_eq!(
        ctx.project().unwrap().read_file("app.yaml").unwrap(),
        "a:\n    b: \"2\"\n"
    );
}
#[test]
fn conversion_does_not_replace_existing_target() {
    let h = setup();
    h.add_file("a.properties", "k=v");
    h.add_file("a.yml", "keep: me");
    h.select_paths(&["/project/a.properties"]);
    let ctx = h.invocation();
    assert!(
        Converter
            .run_command("convert", &ctx, None)
            .unwrap_err()
            .to_string()
            .contains("已存在")
    );
    assert_eq!(
        ctx.project().unwrap().read_file("a.yml").unwrap(),
        "keep: me"
    );
}
#[test]
fn no_writes_on_bad_input() {
    let h = setup();
    h.add_file("a.yml", "broken: [");
    for sel in [
        &["/project/a.yml"][..],
        &["/project/a.yml", "/project/b.yml"],
        &["/project/a.txt"],
        &[],
    ] {
        h.select_paths(sel);
        assert!(
            Converter
                .run_command("convert", &h.invocation(), None)
                .is_err()
        );
    }
    assert!(
        !h.invocation()
            .project()
            .unwrap()
            .exists("a.properties")
            .unwrap()
    );
}
#[test]
fn rename_action_is_lazy_confirmed_and_utf16_aware() {
    let h = setup();
    let doc = Document {
        path: "/project/app.yml".into(),
        language: "yaml".into(),
        version: 2,
        text: "a: 🚀".into(),
    };
    let action = Converter
        .file_actions(&doc, Range::default())
        .pop()
        .unwrap();
    assert!(action.operations.is_empty() && action.edits.is_empty());
    h.answer_next_prompt(None);
    assert_eq!(
        Converter.resolve_file_action(&doc, action.clone()),
        Err(Error::Cancelled)
    );
    h.answer_next_prompt(Some(&["yes"]));
    let resolved = Converter.resolve_file_action(&doc, action).unwrap();
    let dest = "/project/app.properties";
    assert_eq!(
        resolved.operations,
        vec![FileOperation::Rename {
            from: doc.path,
            to: dest.to_owned()
        }]
    );
    assert_eq!(resolved.edits[0].0, dest);
    assert_eq!(resolved.edits[0].1[0].range.end, Position::new(0, 5));
    assert_eq!(resolved.edits[0].1[0].text, "a=🚀\n");
    assert_eq!(resolved.open.as_deref(), Some(dest));
}

#[test]
fn maven_spring_placeholder_round_trip() {
    let input = "spring:\r\n  profiles:\r\n    active: @profiles.active@ # 选择环境\r\n  cloud:\r\n    nacos:\r\n      server-addr: @nacos.server@\r\n      group: @nacos.config.group@\r\n";
    let props = to_properties(input);
    assert_eq!(
        props,
        "spring.profiles.active=@profiles.active@\nspring.cloud.nacos.server-addr=@nacos.server@\nspring.cloud.nacos.group=@nacos.config.group@\n"
    );
    let yaml = to_yaml(&props);
    assert_eq!(
        parsed(&yaml)["spring"]["profiles"]["active"],
        "@profiles.active@"
    );
    assert_eq!(to_properties(&yaml), props);
}
#[test]
fn maven_lists_maps_and_multidoc() {
    let input = "hosts: [@host-1@:@port@, @host_2@/api, '${HOST}']\nitems:\n  - @v1@\n  - @v2@\n---\nbuild: {name: @project.artifactId@-@project.version@.jar}\n";
    let props = to_properties(input);
    assert_eq!(
        props,
        "hosts[0]=@host-1@:@port@\nhosts[1]=@host_2@/api\nhosts[2]=${HOST}\nitems[0]=@v1@\nitems[1]=@v2@\n#---\nbuild.name=@project.artifactId@-@project.version@.jar\n"
    );
    assert_eq!(to_properties(&to_yaml(&props)), props);
}
#[test]
fn maven_keeps_literal_and_quoted_text() {
    let input = "a: '@p@'\nb: \"@p@\"\nc: user@example.org\nd: |\n  @p@\n  x: @foo@\ne: @version@\nf: \"\\uE000\\U0000E001\u{e002}\"\n";
    let p = to_properties(input);
    assert_eq!(
        p,
        "a=@p@\nb=@p@\nc=user@example.org\nd=@p@\\nx: @foo@\\n\ne=@version@\nf=\u{e000}\u{e001}\u{e002}\n"
    );
}
#[test]
fn maven_rejects_malformed_values_and_other_yaml_errors() {
    for input in [
        "a: @bad",
        "a: @@",
        "a: @bad name@",
        "a: @ok@\nb: [",
        "a: @x@\na: @y@",
    ] {
        assert!(convert(input, true, &defaults()).is_err(), "{input}");
    }
}

#[test]
fn spring_expressions_and_quoted_values_round_trip() {
    let input = include_str!("../examples/spring/placeholders.yml");
    let props = include_str!("../examples/spring/placeholders.properties");
    assert_eq!(to_properties(input), props);
    let output = to_yaml(props);
    let reference = input.replace("profile: @profiles.active@", "profile: '@profiles.active@'");
    assert_eq!(parsed(&output), parsed(&reference));
    assert_eq!(to_properties(&output), props);
}

#[test]
fn maven_and_spring_via_project_command() {
    let h = setup();
    let src = include_str!("../examples/spring/placeholders.yml");
    h.add_file("mixed.yml", src);
    h.select_paths(&["/project/mixed.yml"]);
    let ctx = h.invocation();
    let project = ctx.project().unwrap();
    Converter.run_command("convert", &ctx, None).unwrap();
    let props = project.read_file("mixed.properties").unwrap();
    assert_eq!(
        props,
        include_str!("../examples/spring/placeholders.properties")
    );
    h.set_setting("extension", r#""yaml""#);
    h.select_paths(&["/project/mixed.properties"]);
    Converter.run_command("convert", &ctx, None).unwrap();
    let restored = project.read_file("mixed.yaml").unwrap();
    assert_eq!(to_properties(&restored), props);
    assert_eq!(project.read_file("mixed.yml").unwrap(), src);
}

#[test]
fn quoted_ambiguous_scalars_can_be_kept_as_strings() {
    let input = "a: 'true'\nb: '123'\nc: 'null'\nd: '3.14'\n";
    let props = to_properties(input);
    let restored = convert(
        &props,
        false,
        &Options {
            infer: false,
            ..defaults()
        },
    )
    .unwrap();
    assert_eq!(parsed(&restored), parsed(input));
}

#[test]
fn default_indent_matches_two_space_spring_documents_and_lists() {
    let h = setup();
    let props = include_str!("../examples/indent/gateway.properties");
    let expected = include_str!("../examples/indent/gateway.yml");
    h.add_file("gateway.properties", props);
    h.select_paths(&["/project/gateway.properties"]);
    let ctx = h.invocation();
    Converter.run_command("convert", &ctx, None).unwrap();
    let output = ctx.project().unwrap().read_file("gateway.yml").unwrap();
    assert_eq!(output, expected);
    assert_eq!(to_properties(&output), props);
}

#[test]
fn yaml_merge_inherits_defaults_and_preserves_explicit_overrides() {
    let yaml = "defaults: &defaults {timeout: 30, retries: 3}\nservice:\n  <<: *defaults\n  timeout: 60\n  port: 8080\n";
    let props = to_properties(yaml);
    let mut lines: Vec<_> = props.lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "defaults.retries=3",
            "defaults.timeout=30",
            "service.port=8080",
            "service.retries=3",
            "service.timeout=60"
        ]
    );
    assert!(convert("service: {<<: 42}", true, &defaults()).is_err());
}

#[test]
fn yaml_skips_empty_documents_without_losing_nested_nulls() {
    let input =
        "---\n# start\n---\nserver: {port: 8080}\n---\n---\nnull\n---\nkey: null\n---\n# end\n";
    assert_eq!(to_properties(input), "server.port=8080\n#---\nkey=null\n");
    assert!(convert("---\n# empty\n---\n", true, &defaults()).is_err());
    assert!(convert("ok: 1\n---\n- invalid", true, &defaults()).is_err());
}

#[test]
fn properties_skips_empty_sections_and_only_separates_real_documents() {
    let input = "#---\n# start\n!---\nserver.port=8080\n#---\n!---\n! empty\n#---\nserver.port=9090\n#---\n# end\n";
    assert_eq!(
        to_yaml(input),
        "server:\n  port: 8080\n---\nserver:\n  port: 9090\n"
    );
    assert!(convert("#---\n! empty\n!---\n", false, &defaults()).is_err());
}

#[test]
fn del_and_c1_controls_round_trip_through_parseable_yaml() {
    for code in 0x7f..=0x9f {
        let props = format!("k=a\\u{code:04X}b\n");
        let yaml = to_yaml(&props);
        let ch = char::from_u32(code).unwrap();
        assert!(!yaml.contains(ch), "unescaped U+{code:04X}");
        assert_eq!(parsed(&yaml)["k"], format!("a{ch}b"));
        assert_eq!(to_properties(&yaml), props);
    }
}

#[test]
fn chained_merge_resolves_inherited_keys_before_sequence_precedence() {
    let yaml = "base: &base {timeout: 30}\ndev: &dev {<<: *base, port: 8080}\nservice: {<<: [*dev, {timeout: 90}]}\n";
    let props = to_properties(yaml);
    assert!(props.lines().any(|s| s == "service.timeout=30"), "{props}");
    assert!(!props.contains("<<"));
}
