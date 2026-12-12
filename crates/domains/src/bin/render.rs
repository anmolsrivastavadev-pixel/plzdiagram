//! `render spec.json out.svg`: lay out an electrical circuit and write it as SVG.
//! Exit 0 on success, 1 with the issues as JSON on stdout, 2 for unusable input.

use same_file::Handle;
use std::{
    fs::OpenOptions,
    io::{self, Write},
    process::ExitCode,
};

use plzdiagram_core::{DiagramSpec, ExportFormat, Exporter, Issue};
use plzdiagram_domains::electrical::{DOMAIN, layout::layout, svg::SvgExporter};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: render <spec.json> <out.svg>");
        return ExitCode::from(2);
    };
    let source = match std::fs::File::open(input).and_then(Handle::from_file) {
        Ok(file) => file,
        Err(error) => return fail(&format!("cannot open {input}: {error}")),
    };
    let spec: DiagramSpec =
        match io::read_to_string(source.as_file()).map(|text| serde_json::from_str(&text)) {
            Ok(Ok(spec)) => spec,
            Ok(Err(error)) => return fail(&format!("{input} is not a valid spec: {error}")),
            Err(error) => return fail(&format!("cannot read {input}: {error}")),
        };
    if spec.domain != DOMAIN.id {
        return issues(&[Issue {
            code: "unsupported_domain",
            path: "/domain".into(),
            message: format!(
                "render draws '{}' diagrams only, not '{}'.",
                DOMAIN.id, spec.domain
            ),
            hint: format!(
                "Set /domain to '{}' or use a domain that has a renderer.",
                DOMAIN.id
            ),
        }]);
    }
    let svg = match layout(&spec) {
        Ok(resolved) => SvgExporter
            .export(&resolved, ExportFormat::Svg)
            .map_err(|mut issue| {
                if let Some(path) = issue.path.strip_prefix("/spec/") {
                    issue.path = format!("/{path}");
                }
                vec![issue]
            }),
        Err(found) => Err(found),
    };
    match svg.map(|svg| write_svg(&source, output, &svg)) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => fail(&format!("cannot write {output}: {error}")),
        Err(found) => issues(&found),
    }
}

fn write_svg(source: &Handle, output: &str, svg: &[u8]) -> io::Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(output)?;
    let mut destination = Handle::from_file(file)?;
    if source == &destination {
        return Err(io::Error::other(
            "output points to the input file. Choose a different SVG path.",
        ));
    }
    destination.as_file().set_len(0)?;
    destination.as_file_mut().write_all(svg)
}

fn issues(found: &[Issue]) -> ExitCode {
    println!(
        "{}",
        serde_json::to_string_pretty(found).expect("issues serialize")
    );
    ExitCode::from(1)
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(2)
}
