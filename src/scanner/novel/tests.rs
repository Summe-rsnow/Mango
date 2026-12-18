use std::io::Write;

use super::epub::MAX_EPUB_ENTRY_BYTES;
use super::txt::split_txt_into_chapters;
use super::xhtml::extract_attr;
use super::*;

#[test]
fn txt_chapter_splitting_and_gbk_decoding() {
    let sample = "序章 开始\n世界很安静。\n第一章 相遇\n风吹过窗边。\n第二章 启程\n踏上旅途。";
    let (gbk_bytes, _, _) = encoding_rs::GB18030.encode(sample);
    let decoded = decode_text_bytes(&gbk_bytes);
    assert_eq!(decoded, sample);

    let chapters = split_txt_into_chapters(&decoded, "测试小说");
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].0, "序章 开始");
    assert_eq!(chapters[1].0, "第一章 相遇");
    assert_eq!(chapters[2].0, "第二章 启程");
}

#[test]
fn txt_file_and_folder_scan_and_load_chapters() {
    let dir = tempfile::tempdir().unwrap();
    let txt_path = dir.path().join("demo.txt");
    std::fs::write(
        &txt_path,
        "第一章 启航\n海风拂面。\n第二章 归途\n灯火通明。",
    )
    .unwrap();

    let scanned = scan_txt_file(txt_path.to_str().unwrap()).expect("txt scan");
    assert_eq!(scanned.name, "demo");
    assert_eq!(scanned.chapters.len(), 2);

    let ch1 = load_novel_chapter(&scanned.chapters[1].path).expect("load txt part");
    assert!(matches!(&ch1[0], NovelBlock::Heading { text, .. } if text == "第二章 归途"));
    assert!(matches!(&ch1[1], NovelBlock::Paragraph { text, .. } if text == "灯火通明。"));

    let folder = dir.path().join("FolderNovel");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("cover.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    std::fs::write(folder.join("01.txt"), "第一段内容。").unwrap();
    std::fs::write(folder.join("02.txt"), "第二段内容。").unwrap();

    let folder_scanned = scan_txt_folder(folder.to_str().unwrap()).expect("folder scan");
    assert_eq!(folder_scanned.name, "FolderNovel");
    assert_eq!(folder_scanned.chapters.len(), 2);
    assert!(
        folder_scanned
            .cover_path
            .as_deref()
            .unwrap()
            .ends_with("cover.png")
    );
    let loaded = load_novel_chapter(&folder_scanned.chapters[0].path).expect("load folder ch");
    assert!(matches!(&loaded[0], NovelBlock::Heading { text, .. } if text == "01"));
    assert!(matches!(&loaded[1], NovelBlock::Paragraph { text, .. } if text == "第一段内容。"));
}

#[test]
fn extract_attr_handles_quotes_case_entities_and_boundaries() {
    let tag = r#"<image xlink:href="OEBPS/img&amp;1.png" HREF = 'fallback.jpg' data-src="x"/>"#;
    assert_eq!(
        extract_attr(tag, "xlink:href").as_deref(),
        Some("OEBPS/img&1.png")
    );
    assert_eq!(extract_attr(tag, "href").as_deref(), Some("fallback.jpg"));
    assert_eq!(extract_attr(tag, "src"), None);
}

#[test]
fn epub_scan_and_load_with_illustration() {
    let dir = tempfile::tempdir().unwrap();
    let epub_path = dir.path().join("demo.epub");
    {
        let file = std::fs::File::create(&epub_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        zip.start_file("META-INF/container.xml", opts).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
                <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
                  <rootfiles>
                    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
                  </rootfiles>
                </container>"#,
        )
        .unwrap();

        zip.start_file("OEBPS/content.opf", opts).unwrap();
        zip.write_all(
            r#"<?xml version="1.0"?>
                <package xmlns="http://www.idpf.org/2007/opf">
                  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
                    <dc:title>测试轻小说</dc:title>
                    <dc:creator>作者甲</dc:creator>
                    <meta name="cover" content="cover-img"/>
                  </metadata>
                  <manifest>
                    <item id="cover-img" href="images/cover.png" media-type="image/png"/>
                    <item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
                  </manifest>
                  <spine>
                    <itemref idref="ch1"/>
                  </spine>
                </package>"#
                .as_bytes(),
        )
        .unwrap();

        zip.start_file("OEBPS/text/ch1.xhtml", opts).unwrap();
        zip.write_all(
            r#"<html><body><h1>第一话</h1><p>你好，世界。</p><img src="../images/cover.png"/></body></html>"#
                .as_bytes(),
        )
        .unwrap();

        zip.start_file("OEBPS/images/cover.png", opts).unwrap();
        zip.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
            .unwrap();
        zip.finish().unwrap();
    }

    let epub_str = epub_path.to_str().unwrap();
    let scanned = scan_epub_file(epub_str).expect("epub scan");
    assert_eq!(scanned.name, "测试轻小说");
    assert_eq!(scanned.author.as_deref(), Some("作者甲"));
    assert_eq!(
        scanned.cover_path.as_deref(),
        Some(format!("{epub_str}::OEBPS/images/cover.png").as_str())
    );
    assert_eq!(scanned.chapters.len(), 1);

    let blocks = load_novel_chapter(&scanned.chapters[0].path).expect("load chapter");
    assert_eq!(blocks.len(), 3);
    assert!(matches!(&blocks[0], NovelBlock::Heading { text, .. } if text == "第一话"));
    assert!(matches!(&blocks[1], NovelBlock::Paragraph { text, .. } if text == "你好，世界。"));
    assert!(matches!(
        &blocks[2],
        NovelBlock::Illustration { src, .. } if src == &format!("{epub_str}::OEBPS/images/cover.png")
    ));
    assert_eq!(scanned.chapters[0].name, "第一话");
    assert_eq!(
        scanned.chapters[0].image_count,
        "第一话".chars().count() as u32 + "你好，世界。".chars().count() as u32
    );
}

#[test]
fn epub_nested_ncx_and_fallback_chapter_detection() {
    let dir = tempfile::tempdir().unwrap();
    let epub_path = dir.path().join("ln.epub");
    {
        let file = std::fs::File::create(&epub_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        zip.start_file("META-INF/container.xml", opts).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
                <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
                  <rootfiles>
                    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
                  </rootfiles>
                </container>"#,
        )
        .unwrap();

        zip.start_file("OEBPS/content.opf", opts).unwrap();
        zip.write_all(
            r#"<?xml version="1.0"?>
                <package xmlns="http://www.idpf.org/2007/opf">
                  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
                    <dc:title>轻小说测试</dc:title>
                  </metadata>
                  <manifest>
                    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
                    <item id="s1" href="Text/Section0001.xhtml" media-type="application/xhtml+xml"/>
                    <item id="s2" href="Text/Section0002.xhtml" media-type="application/xhtml+xml"/>
                    <item id="s3" href="Text/Section0003.xhtml" media-type="application/xhtml+xml"/>
                    <item id="s4" href="Text/Section0004.xhtml" media-type="application/xhtml+xml"/>
                    <item id="s5" href="Text/Section0005.xhtml" media-type="application/xhtml+xml"/>
                    <item id="s6" href="Text/Section0006.xhtml" media-type="application/xhtml+xml"/>
                    <item id="img1" href="Images/p1.png" media-type="image/png"/>
                  </manifest>
                  <spine toc="ncx">
                    <itemref idref="s1"/>
                    <itemref idref="s2"/>
                    <itemref idref="s3"/>
                    <itemref idref="s4"/>
                    <itemref idref="s5"/>
                    <itemref idref="s6" linear="no"/>
                  </spine>
                </package>"#
                .as_bytes(),
        )
        .unwrap();

        zip.start_file("OEBPS/toc.ncx", opts).unwrap();
        zip.write_all(
            r#"<?xml version="1.0"?>
                <ncx xmlns="http://www.daisy.org/z3986/2005/ncx/">
                  <navMap>
                    <navPoint id="v1" playOrder="1">
                      <navLabel><text>第一卷</text></navLabel>
                      <content src="Text/Section0001.xhtml"/>
                      <navPoint id="c1" playOrder="2">
                        <navLabel><text>第一章</text></navLabel>
                        <content src="Text/Section0002.xhtml"/>
                      </navPoint>
                    </navPoint>
                  </navMap>
                </ncx>"#
                .as_bytes(),
        )
        .unwrap();

        zip.start_file("OEBPS/Text/Section0001.xhtml", opts)
            .unwrap();
        zip.write_all("<html><body><p>卷首语。</p></body></html>".as_bytes())
            .unwrap();

        zip.start_file("OEBPS/Text/Section0002.xhtml", opts)
            .unwrap();
        zip.write_all("<html><body><h1>第一章</h1><p>扉页引言。</p></body></html>".as_bytes())
            .unwrap();

        zip.start_file("OEBPS/Text/Section0003.xhtml", opts)
            .unwrap();
        zip.write_all(
            "<html><head><title>第一章</title></head><body><h1>第一章</h1><p>接着上文继续叙述。</p></body></html>"
                .as_bytes(),
        )
        .unwrap();

        zip.start_file("OEBPS/Text/Section0004.xhtml", opts)
            .unwrap();
        zip.write_all(r#"<html><body><img src="../Images/p1.png"/></body></html>"#.as_bytes())
            .unwrap();

        zip.start_file("OEBPS/Text/Section0005.xhtml", opts)
            .unwrap();
        zip.write_all(b"<html><body><p>   </p></body></html>")
            .unwrap();

        zip.start_file("OEBPS/Text/Section0006.xhtml", opts)
            .unwrap();
        zip.write_all("<html><body><p>注释</p></body></html>".as_bytes())
            .unwrap();

        zip.start_file("OEBPS/Images/p1.png", opts).unwrap();
        zip.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
            .unwrap();
        zip.finish().unwrap();
    }

    let scanned = scan_epub_file(epub_path.to_str().unwrap()).expect("epub scan");
    let names: Vec<&str> = scanned.chapters.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["第一卷", "第一章", "插图 1"]);
    assert!(scanned.chapters[1].image_count > 0);
    assert_eq!(scanned.chapters[2].image_count, 0);

    let ch1_blocks = load_novel_chapter(&scanned.chapters[1].path).expect("load merged ch1");
    assert_eq!(ch1_blocks.len(), 3);
    assert!(matches!(&ch1_blocks[0], NovelBlock::Heading { text, .. } if text == "第一章"));
    assert!(matches!(&ch1_blocks[1], NovelBlock::Paragraph { text, .. } if text == "扉页引言。"));
    assert!(matches!(
        &ch1_blocks[2],
        NovelBlock::Paragraph { text, .. } if text == "接着上文继续叙述。"
    ));
}

#[test]
fn epub_rejects_oversized_xml_entry() {
    let dir = tempfile::tempdir().unwrap();
    let epub_path = dir.path().join("bomb.epub");
    {
        let file = std::fs::File::create(&epub_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/container.xml", opts).unwrap();
        let chunk = vec![b' '; 1024 * 1024];
        let total_mb = (MAX_EPUB_ENTRY_BYTES / (1024 * 1024)) + 1;
        for _ in 0..total_mb {
            zip.write_all(&chunk).unwrap();
        }
        zip.finish().unwrap();
    }
    assert!(scan_epub_file(epub_path.to_str().unwrap()).is_none());
}
