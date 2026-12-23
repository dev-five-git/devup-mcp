#[tokio::test]
async fn summary_compacts_and_merges_findings() -> anyhow::Result<()> {
    let output = validate(json!({"detail":"summary","tsx":"<><Text maxLength={1} /><Text maxLength={1} /></>"})).await?;
    assert_eq!(output["detail"], "summary");
    assert!(output.get("navigation").is_none());
    assert!(output.get("verificationScope").is_none());
    assert!(output.get("checkedTokens").is_none());
    assert!(output["violationCounts"]["error"].as_u64().unwrap() >= 2);
    let rows = output["violations"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["count"] == 2));
    assert!(rows.iter().all(|row| row.get("context").is_none() && row.get("byteRange").is_none()));
    Ok(())
}

#[tokio::test]
async fn summary_caps_distinct_findings_without_losing_error_counts() -> anyhow::Result<()> {
    let elements = (0..105).map(|index| format!("<Text invalidProp{index}={{1}} />")).collect::<String>();
    let output = validate(json!({"detail":"summary","tsx":format!("<>\n{elements}</>")})).await?;
    assert_eq!(output["violations"].as_array().unwrap().len(), 100);
    assert_eq!(
        output["violationsTruncated"],
        json!({"shown":100,"total":105,"hiddenBySeverity":{"error":5},"order":"error, warning, info"})
    );
    assert_eq!(output["violationCounts"]["error"], 105);
    assert!(output["violations"].as_array().unwrap().iter().all(|row| row["line"] == 2));
    Ok(())
}

#[tokio::test]
async fn summary_lists_warnings_before_info_and_layout_risks_point_at_their_element() -> anyhow::Result<()> {
    let tsx = "export function A() {\n  return (\n    <Box>\n      <Flex flexDir=\"column\"><Text>01</Text></Flex>\n      <Flex flexDir=\"column\"><Text>02</Text></Flex>\n    </Box>\n  )\n}\nconst B = () => <Box color=\"#123456\" />";
    let output = validate(json!({"detail":"summary","tsx":tsx})).await?;
    let rows = output["violations"].as_array().unwrap();
    let ranks = rows
        .iter()
        .map(|row| match row["severity"].as_str() { Some("error") => 0, Some("warning") => 1, _ => 2 })
        .collect::<Vec<_>>();
    assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{rows:?}");
    let order = rows.iter().find(|row| row["rule"] == "column-reading-order").expect("column-reading-order");
    assert_eq!(order["line"], 3, "{order:?}");
    Ok(())
}

#[tokio::test]
async fn summary_groups_hardcoded_values_across_files() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("devup-validation-group-{}", rand::random::<u64>()));
    std::fs::create_dir_all(root.join("src"))?;
    std::fs::write(root.join("devup.json"), r#"{"theme":{"length":{"default":{"space8":"8px"}}}}"#)?;
    std::fs::write(root.join("src/A.tsx"), "export function A() { return <Box gap=\"8px\" p=\"8px\" left=\"0px\" /> }")?;
    std::fs::write(root.join("src/B.tsx"), "export function B() {\n  return <Box gap=\"8px\" />\n}")?;
    let output = validate(json!({"paths":["src"],"projectRoot":root,"detail":"summary"})).await?;
    let rows = output["violations"].as_array().unwrap();
    let grouped = rows.iter().filter(|row| row["value"] == "8px").collect::<Vec<_>>();
    assert_eq!(grouped.len(), 1, "{rows:?}");
    let row = grouped[0];
    assert_eq!(row["count"], 3);
    assert_eq!(row["tokens"], json!(["$space8"]));
    assert_eq!(row["props"], json!(["gap", "p"]));
    assert_eq!(row["files"].as_array().unwrap().len(), 2);
    assert!(!rows.iter().any(|row| row["value"] == "0px"));
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[tokio::test]
async fn paths_expands_sources_and_uses_disk_theme() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("devup-validation-paths-{}", rand::random::<u64>()));
    std::fs::create_dir_all(root.join("src/app"))?;
    std::fs::create_dir_all(root.join("src/components"))?;
    std::fs::create_dir_all(root.join("src/node_modules"))?;
    std::fs::create_dir_all(root.join("src/.next"))?;
    std::fs::write(root.join("devup.json"), r##"{"theme":{"colors":{"default":{"bg":"#ffffff"}}}}"##)?;
    std::fs::write(root.join("src/app/page.tsx"), "export default function HomePage() { return <Box bg=\"$bg\" /> }")?;
    std::fs::write(root.join("src/components/Card.tsx"), "export function Card() { return <Text maxLength={2} /> }")?;
    std::fs::write(root.join("src/node_modules/ignored.tsx"), "invalid")?;
    std::fs::write(root.join("src/.next/ignored.tsx"), "invalid")?;
    for detail in ["summary", "full"] {
        let output = validate(json!({"paths":["src"],"projectRoot":root,"detail":detail})).await?;
        assert_eq!(output["pathsRead"], 2);
        assert_eq!(output["themeAvailable"], true);
        assert!(!output["violations"].as_array().unwrap().iter().any(|row| row["rule"] == "unknown-token"));
        assert!(output["violations"].as_array().unwrap().iter().any(|row| row["sourceName"] == "src/components/Card.tsx" || row["path"] == "src/components/Card.tsx"));
    }
    assert!(validate(json!({"paths":["src"],"tsx":"<Box />","projectRoot":root})).await.is_err());
    assert!(validate(json!({"paths":[root.parent().unwrap()],"projectRoot":root})).await.is_err());
    std::fs::remove_dir_all(root)?;
    Ok(())
}

/// Reading all of src for a global style applied the limits of the requested
/// paths, so a project of more than 512 sources refused even one file.
#[tokio::test]
async fn one_file_of_a_large_project_is_validated_with_its_global_styles() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("devup-large-src-{}", rand::random::<u64>()));
    std::fs::create_dir_all(root.join("src"))?;
    std::fs::write(root.join("package.json"), "{}")?;
    for index in 0..520 {
        std::fs::write(root.join(format!("src/m{index}.ts")), "export const a = 1;")?;
    }
    let button = r#"import { Box } from "@devup-ui/react";
export function Open({ w }: { w: number }) { return <Box as="button" onClick={open} w={w} />; }"#;
    std::fs::write(root.join("src/Open.tsx"), button)?;
    let react = root.join("node_modules/@devup-ui/react");
    std::fs::create_dir_all(&react)?;
    std::fs::write(react.join("package.json"), r#"{"version":"1.1.2","exports":{"./scale":{}}}"#)?;
    let input = json!({"paths":["src/Open.tsx"],"projectRoot":root,"detail":"full"});
    let without = validate(input.clone()).await;
    std::fs::write(root.join("src/global.ts"), "globalCss({ button: { cursor: 'pointer' } });")?;
    let with = validate(input).await;
    std::fs::remove_dir_all(&root)?;
    let (without, with) = (without?, with?);
    let count = |out: &Value, rule: &str| {
        out["violations"].as_array().unwrap().iter().filter(|finding| finding["rule"] == rule).count()
    };
    assert_eq!(count(&without, "missing-cursor"), 1, "{without}");
    assert_eq!(count(&with, "missing-cursor"), 0, "{with}");
    let length = with["violations"].as_array().unwrap().iter().find(|finding| finding["rule"] == "runtime-length-number").unwrap();
    assert_eq!(length["severity"], "warning");
    assert_eq!(length["devupUiVersion"], "1.1.2");
    assert!(length["message"].as_str().unwrap().contains("@devup-ui/react 1.1.2 reads"), "{length}");
    Ok(())
}
