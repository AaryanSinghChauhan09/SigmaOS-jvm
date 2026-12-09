//! Java class-file model: magic/version check, constant-pool parse,
//! field/method tables, access flags, and attribute scanning.
//! Covers the JVMS §4 structures needed for tooling (javap-like).

/// Parsed class file.
#[derive(Debug, Clone)]
pub struct ClassFile {
    pub minor_version: u16,
    pub major_version: u16,
    pub constant_pool: Vec<ConstantPoolEntry>,
    pub access_flags: u16,
    pub this_class: u16,
    pub super_class: u16,
    pub interfaces: Vec<u16>,
    pub fields: Vec<Member>,
    pub methods: Vec<Member>,
    /// Raw attribute names collected (Code, Exceptions, InnerClasses…).
    pub attributes: Vec<String>,
}

impl ClassFile {
    /// Java version name for major version.
    pub fn java_version(&self) -> String {
        let v = self.major_version;
        match v {
            45 => "1.1".into(),
            46 => "1.2".into(),
            47 => "1.3".into(),
            48 => "1.4".into(),
            49 => "5".into(),
            50 => "6".into(),
            51 => "7".into(),
            52 => "8".into(),
            53 => "9".into(),
            54 => "10".into(),
            55 => "11".into(),
            56 => "12".into(),
            57 => "13".into(),
            58 => "14".into(),
            59 => "15".into(),
            60 => "16".into(),
            61 => "17".into(),
            62 => "18".into(),
            63 => "19".into(),
            64 => "20".into(),
            65 => "21".into(),
            66 => "22".into(),
            67 => "23".into(),
            68 => "24".into(),
            69 => "25".into(),
            70 => "26".into(),
            other => format!("major={other}"),
        }
    }

    /// Resolve a CONSTANT_Utf8 entry by index.
    pub fn utf8(&self, idx: u16) -> Option<&str> {
        match self.constant_pool.get(idx as usize) {
            Some(ConstantPoolEntry::Utf8(s)) => Some(s),
            _ => None,
        }
    }

    /// Class name of this_class (internal form, dots).
    pub fn class_name(&self) -> Option<String> {
        self.class_name_of(self.this_class)
    }
    pub fn super_name(&self) -> Option<String> {
        if self.super_class == 0 {
            return None;
        }
        self.class_name_of(self.super_class)
    }

    fn class_name_of(&self, idx: u16) -> Option<String> {
        match self.constant_pool.get(idx as usize) {
            Some(ConstantPoolEntry::Class(name_idx)) => {
                self.utf8(*name_idx).map(|s| s.replace('/', "."))
            }
            _ => None,
        }
    }

    /// Whether the class is an interface.
    pub fn is_interface(&self) -> bool {
        self.access_flags & 0x0200 != 0
    }
    pub fn is_abstract(&self) -> bool {
        self.access_flags & 0x0400 != 0
    }
    pub fn is_final(&self) -> bool {
        self.access_flags & 0x0010 != 0
    }
    /// Access flags decoded to names.
    pub fn flags(&self) -> Vec<&'static str> {
        decode_class_flags(self.access_flags)
    }
}

pub fn decode_class_flags(f: u16) -> Vec<&'static str> {
    let mut out = Vec::new();
    if f & 0x0001 != 0 {
        out.push("public");
    }
    if f & 0x0010 != 0 {
        out.push("final");
    }
    if f & 0x0020 != 0 {
        out.push("super");
    }
    if f & 0x0200 != 0 {
        out.push("interface");
    }
    if f & 0x0400 != 0 {
        out.push("abstract");
    }
    if f & 0x1000 != 0 {
        out.push("synthetic");
    }
    if f & 0x2000 != 0 {
        out.push("annotation");
    }
    if f & 0x4000 != 0 {
        out.push("enum");
    }
    if f & 0x8000 != 0 {
        out.push("module");
    }
    out
}

/// Constant pool entry (tag-discriminated).
#[derive(Debug, Clone, PartialEq)]
pub enum ConstantPoolEntry {
    /// tag 1
    Utf8(String),
    /// tag 3
    Integer(i32),
    /// tag 4
    Float(f32),
    /// tag 5 (takes two slots)
    Long(i64),
    /// tag 6 (takes two slots)
    Double(f64),
    /// tag 7 — name index into Utf8
    Class(u16),
    /// tag 8 — name-and-type index
    String(u16),
    /// tag 9
    FieldRef {
        class: u16,
        name_and_type: u16,
    },
    /// tag 10
    MethodRef {
        class: u16,
        name_and_type: u16,
    },
    /// tag 11
    InterfaceMethodRef {
        class: u16,
        name_and_type: u16,
    },
    /// tag 12
    NameAndType {
        name: u16,
        descriptor: u16,
    },
    /// tag 15
    MethodHandle {
        kind: u8,
        reference: u16,
    },
    /// tag 16
    MethodType(u16),
    /// tag 17
    Dynamic {
        bootstrap: u16,
        name_and_type: u16,
    },
    /// tag 18
    InvokeDynamic {
        bootstrap: u16,
        name_and_type: u16,
    },
    /// tag 19 / 20 (module/package)
    Module(u16),
    Package(u16),
    /// Unparsed/unknown tag.
    Unknown {
        tag: u8,
    },
}

/// Field or method table entry.
#[derive(Debug, Clone)]
pub struct Member {
    pub access_flags: u16,
    pub name_index: u16,
    pub descriptor_index: u16,
    pub attributes: Vec<Attribute>,
}

impl Member {
    pub fn name<'a>(&self, cp: &'a [ConstantPoolEntry]) -> Option<&'a str> {
        utf8_of(cp, self.name_index)
    }
    pub fn descriptor<'a>(&self, cp: &'a [ConstantPoolEntry]) -> Option<&'a str> {
        utf8_of(cp, self.descriptor_index)
    }
    /// Decoded flags: public/private/protected/static/final/...
    pub fn flags(&self, is_method: bool) -> Vec<&'static str> {
        decode_member_flags(self.access_flags, is_method)
    }
}

pub fn decode_member_flags(f: u16, is_method: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if f & 0x0001 != 0 {
        out.push("public");
    }
    if f & 0x0002 != 0 {
        out.push("private");
    }
    if f & 0x0004 != 0 {
        out.push("protected");
    }
    if f & 0x0008 != 0 {
        out.push("static");
    }
    if f & 0x0010 != 0 {
        out.push("final");
    }
    if f & 0x0020 != 0 {
        out.push("synchronized");
    }
    if f & 0x0040 != 0 {
        out.push(if is_method { "bridge" } else { "volatile" });
    }
    if f & 0x0080 != 0 {
        out.push(if is_method { "varargs" } else { "transient" });
    }
    if f & 0x0100 != 0 {
        out.push("native");
    }
    if f & 0x0400 != 0 {
        out.push("abstract");
    }
    if f & 0x1000 != 0 {
        out.push("synthetic");
    }
    if f & 0x2000 != 0 {
        out.push("annotation");
    }
    if f & 0x4000 != 0 {
        out.push("enum");
    }
    out
}

/// A class-file attribute (name + raw info bytes).
#[derive(Debug, Clone)]
pub struct Attribute {
    pub name_index: u16,
    pub info: Vec<u8>,
}

impl Attribute {
    pub fn name<'a>(&self, cp: &'a [ConstantPoolEntry]) -> Option<&'a str> {
        utf8_of(cp, self.name_index)
    }
}

fn utf8_of(cp: &[ConstantPoolEntry], idx: u16) -> Option<&str> {
    match cp.get(idx as usize) {
        Some(ConstantPoolEntry::Utf8(s)) => Some(s),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClassError {
    TooShort,
    BadMagic(u32),
    UnsupportedVersion { minor: u16, major: u16 },
    Truncated { at: usize },
    BadTag { tag: u8, at: usize },
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn u1(&mut self) -> Result<u8, ClassError> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or(ClassError::Truncated { at: self.pos })?;
        self.pos += 1;
        Ok(b)
    }
    fn u2(&mut self) -> Result<u16, ClassError> {
        let hi = self.u1()? as u16;
        let lo = self.u1()? as u16;
        Ok((hi << 8) | lo)
    }
    fn u4(&mut self) -> Result<u32, ClassError> {
        let a = self.u2()? as u32;
        let b = self.u2()? as u32;
        Ok((a << 16) | b)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], ClassError> {
        let end = self.pos + n;
        let s = self
            .data
            .get(self.pos..end)
            .ok_or(ClassError::Truncated { at: self.pos })?;
        self.pos = end;
        Ok(s)
    }
}

/// Parse a .class file. Rejects non-class magic and implausible versions.
pub fn parse(data: &[u8]) -> Result<ClassFile, ClassError> {
    let mut r = Reader { data, pos: 0 };
    let magic = r.u4()?;
    if magic != 0xCAFEBABE {
        return Err(ClassError::BadMagic(magic));
    }
    let minor = r.u2()?;
    let major = r.u2()?;
    if !(45..=70).contains(&major) {
        return Err(ClassError::UnsupportedVersion { minor, major });
    }
    let cp_count = r.u2()? as usize;
    let mut cp: Vec<ConstantPoolEntry> = vec![ConstantPoolEntry::Unknown { tag: 0 }]; // 1-based
    #[allow(clippy::explicit_counter_loop)]
    let mut i = 1usize;
    while i < cp_count {
        let tag = r.u1()?;
        let entry = match tag {
            1 => {
                let len = r.u2()? as usize;
                let raw = r.bytes(len)?;
                // modified UTF-8: decode leniently as UTF-8, replacing errors
                let s = String::from_utf8_lossy(raw).into_owned();
                ConstantPoolEntry::Utf8(s)
            }
            3 => ConstantPoolEntry::Integer(r.u4()? as i32),
            4 => ConstantPoolEntry::Float(f32::from_bits(r.u4()?)),
            5 => {
                let hi = r.u4()? as u64;
                let lo = r.u4()? as u64;
                cp.push(ConstantPoolEntry::Long(((hi << 32) | lo) as i64));
                i += 2;
                continue;
            }
            6 => {
                let hi = r.u4()? as u64;
                let lo = r.u4()? as u64;
                cp.push(ConstantPoolEntry::Double(f64::from_bits((hi << 32) | lo)));
                i += 2;
                continue;
            }
            7 => ConstantPoolEntry::Class(r.u2()?),
            8 => ConstantPoolEntry::String(r.u2()?),
            9..=11 => {
                let class = r.u2()?;
                let nat = r.u2()?;
                match tag {
                    9 => ConstantPoolEntry::FieldRef {
                        class,
                        name_and_type: nat,
                    },
                    10 => ConstantPoolEntry::MethodRef {
                        class,
                        name_and_type: nat,
                    },
                    _ => ConstantPoolEntry::InterfaceMethodRef {
                        class,
                        name_and_type: nat,
                    },
                }
            }
            12 => ConstantPoolEntry::NameAndType {
                name: r.u2()?,
                descriptor: r.u2()?,
            },
            15 => ConstantPoolEntry::MethodHandle {
                kind: r.u1()?,
                reference: r.u2()?,
            },
            16 => ConstantPoolEntry::MethodType(r.u2()?),
            17 => ConstantPoolEntry::Dynamic {
                bootstrap: r.u2()?,
                name_and_type: r.u2()?,
            },
            18 => ConstantPoolEntry::InvokeDynamic {
                bootstrap: r.u2()?,
                name_and_type: r.u2()?,
            },
            19 => ConstantPoolEntry::Module(r.u2()?),
            20 => ConstantPoolEntry::Package(r.u2()?),
            _ => return Err(ClassError::BadTag { tag, at: r.pos - 1 }),
        };
        cp.push(entry);
        i += 1;
    }
    let access_flags = r.u2()?;
    let this_class = r.u2()?;
    let super_class = r.u2()?;
    let if_count = r.u2()? as usize;
    let mut interfaces = Vec::with_capacity(if_count);
    for _ in 0..if_count {
        interfaces.push(r.u2()?);
    }
    let fields = parse_members(&mut r, &cp)?;
    let methods = parse_members(&mut r, &cp)?;
    let attr_count = r.u2()? as usize;
    let mut attributes = Vec::new();
    for _ in 0..attr_count {
        let a = parse_attribute(&mut r)?;
        if let Some(n) = a.name(&cp) {
            attributes.push(n.to_string());
        }
        // keep last attr? we already consumed; store names only
        let _ = a;
    }
    Ok(ClassFile {
        minor_version: minor,
        major_version: major,
        constant_pool: cp,
        access_flags,
        this_class,
        super_class,
        interfaces,
        fields,
        methods,
        attributes,
    })
}

fn parse_members(r: &mut Reader, cp: &[ConstantPoolEntry]) -> Result<Vec<Member>, ClassError> {
    let count = r.u2()? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let access_flags = r.u2()?;
        let name_index = r.u2()?;
        let descriptor_index = r.u2()?;
        let ac = r.u2()? as usize;
        let mut attrs = Vec::with_capacity(ac);
        for _ in 0..ac {
            attrs.push(parse_attribute(r)?);
        }
        let _ = cp;
        out.push(Member {
            access_flags,
            name_index,
            descriptor_index,
            attributes: attrs,
        });
    }
    Ok(out)
}

fn parse_attribute(r: &mut Reader) -> Result<Attribute, ClassError> {
    let name_index = r.u2()?;
    let len = r.u4()? as usize;
    let info = r.bytes(len)?.to_vec();
    Ok(Attribute { name_index, info })
}

/// Build a small valid class file for tests (Hello extends Object, one method).
#[cfg(test)]
fn build_test_class() -> Vec<u8> {
    let utf8s: Vec<&[u8]> = vec![
        b"Hello",            // 1
        b"java/lang/Object", // 2
        b"<init>",           // 3
        b"()V",              // 4
        b"Code",             // 5
        b"Hello.java",       // 6 (source file value)
        b"SourceFile",       // 7 (attr name)
    ];
    let mut d = Vec::new();
    d.extend(0xCAFEBABEu32.to_be_bytes());
    d.extend(0u16.to_be_bytes());
    d.extend(52u16.to_be_bytes());
    d.extend((utf8s.len() as u16 + 3).to_be_bytes()); // cp_count: utf8s + 2 Class entries
                                                      // entries 1..6 utf8, 7 class->1, 8 class->2
    for u in &utf8s {
        d.push(1);
        d.extend((u.len() as u16).to_be_bytes());
        d.extend(*u);
    }
    d.push(7);
    d.extend(1u16.to_be_bytes()); // 7: Class Hello
    d.push(7);
    d.extend(2u16.to_be_bytes()); // 8: Class Object
                                  // access_flags, this_class, super_class
    d.extend(0x0021u16.to_be_bytes());
    d.extend(8u16.to_be_bytes());
    d.extend(9u16.to_be_bytes());
    d.extend(0u16.to_be_bytes()); // interfaces_count
    d.extend(0u16.to_be_bytes()); // fields_count
                                  // methods_count=1: <init>()V public, attrs: Code + SourceFile? keep Code only
    d.extend(1u16.to_be_bytes());
    d.extend(0x0001u16.to_be_bytes()); // public
    d.extend(3u16.to_be_bytes()); // name <init>
    d.extend(4u16.to_be_bytes()); // desc ()V
    d.extend(1u16.to_be_bytes()); // attributes_count=1
    d.extend(5u16.to_be_bytes()); // name_index Code
                                  // Code attribute info: max_stack,max_locals,code_length,code,exc,attrs
    let code: &[u8] = &[0x2a, 0xb7, 0x00, 0x01, 0xb1]; // aload_0 invokespecial return (fake)
    let mut info = Vec::new();
    info.extend(1u16.to_be_bytes()); // max_stack
    info.extend(1u16.to_be_bytes()); // max_locals
    info.extend((code.len() as u32).to_be_bytes());
    info.extend(code);
    info.extend(0u16.to_be_bytes()); // exception_table_length
    info.extend(0u16.to_be_bytes()); // attributes_count
    d.extend((info.len() as u32).to_be_bytes());
    d.extend(&info);
    // class attributes_count=1: SourceFile
    d.extend(1u16.to_be_bytes());
    d.extend(7u16.to_be_bytes()); // name_index "SourceFile"
    d.extend(2u32.to_be_bytes()); // length=2 (u4!)
    d.extend(6u16.to_be_bytes()); // sourcefile_index -> "Hello.java"
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_minimal() {
        // Build a real minimal class via helper below
        let data = build_test_class();
        let cf = parse(&data).unwrap();
        assert_eq!(cf.major_version, 52);
        assert_eq!(cf.java_version(), "8");
        assert_eq!(cf.class_name().as_deref(), Some("Hello"));
        assert_eq!(cf.super_name().as_deref(), Some("java.lang.Object"));
        assert!(!cf.is_final());
        assert!(cf.flags().contains(&"public"));
    }

    #[test]
    fn rejects_bad_magic() {
        let mut d = vec![0u8; 16];
        d[0..4].copy_from_slice(&0xDEADBEEFu32.to_be_bytes());
        assert!(matches!(parse(&d), Err(ClassError::BadMagic(_))));
    }

    #[test]
    fn rejects_truncated() {
        let mut d = Vec::new();
        d.extend(0xCAFEBABEu32.to_be_bytes());
        d.extend(0u16.to_be_bytes());
        d.extend(52u16.to_be_bytes());
        d.extend(1u16.to_be_bytes()); // cp_count=1 → no entries
        assert!(parse(&d).is_err());
    }

    #[test]
    fn member_flags_decode() {
        assert_eq!(decode_member_flags(0x0009, true), vec!["public", "static"]);
        assert_eq!(
            decode_member_flags(0x0401, true),
            vec!["public", "abstract"]
        );
        let f = decode_member_flags(0x0002 | 0x0080, false);
        assert!(f.contains(&"private"));
        assert!(f.contains(&"transient"));
    }
}
