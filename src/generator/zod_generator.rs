use crate::parser::ast::{Enum, Field, FieldLabel, FieldType, Message, ProtoFile};
use std::fmt::Write;

pub fn generate_zod_schemas(proto_files: &[ProtoFile]) -> String {
    let mut output = String::from("import { z } from \"zod\";\n\n");

    for proto_file in proto_files {
        // Enums first: messages reference them and `const` is not hoisted.
        for enum_def in &proto_file.enums {
            generate_enum_schema(&mut output, enum_def);
        }

        for message in &proto_file.messages {
            generate_message_schema(&mut output, message);
        }
    }

    output
}

fn generate_message_schema(output: &mut String, message: &Message) {
    writeln!(output, "const {} = z.object({{", message.name).unwrap();
    for field in &message.fields {
        generate_field_schema(output, field);
    }
    writeln!(output, "}});").unwrap();
}

fn generate_field_schema(output: &mut String, field: &Field) {
    let mut field_type = match &field.label {
        FieldLabel::Repeated => format!("z.array({})", generate_field_type(&field.typ)),
        FieldLabel::Optional | FieldLabel::Required => generate_field_type(&field.typ),
    };

    if field.label == FieldLabel::Optional {
        field_type.push_str(".optional()");
    }

    writeln!(output, "  {}: {},", field.name, field_type).unwrap();
}

fn generate_field_type(field_type: &FieldType) -> String {
    match field_type {
        FieldType::Double | FieldType::Float => "z.number()",
        FieldType::Int32
        | FieldType::Int64
        | FieldType::UInt32
        | FieldType::UInt64
        | FieldType::SInt32
        | FieldType::SInt64
        | FieldType::Fixed32
        | FieldType::Fixed64
        | FieldType::SFixed32
        | FieldType::SFixed64 => "z.number().int()",
        FieldType::Bool => "z.boolean()",
        FieldType::String => "z.string()",
        FieldType::Bytes => "z.instanceof(Uint8Array)",
        // shortcut: the package prefix is dropped, so same-named types from two packages collide; prefix names with the package when that happens.
        FieldType::MessageOrEnum(name) => return name.rsplit('.').next().unwrap().to_string(),
        FieldType::Map(_, value_type) => {
            return format!("z.record(z.string(), {})", generate_field_type(value_type))
        }
    }
    .to_string()
}

fn generate_enum_schema(output: &mut String, enum_def: &Enum) {
    writeln!(output, "const {} = z.enum([", enum_def.name).unwrap();
    for value in &enum_def.values {
        writeln!(output, "  \"{}\",", value.name).unwrap();
    }
    writeln!(output, "]);").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::ast::NumberValue;

    #[test]
    fn generates_repeated_optional_and_map_field_schemas() {
        let mut message = Message::new("Example".to_string());
        message.fields = vec![
            Field {
                name: "names".to_string(),
                number: NumberValue::DecimalInt(1),
                label: FieldLabel::Repeated,
                typ: FieldType::String,
                options: Vec::new(),
            },
            Field {
                name: "labels".to_string(),
                number: NumberValue::DecimalInt(2),
                label: FieldLabel::Optional,
                typ: FieldType::Map(Box::new(FieldType::String), Box::new(FieldType::Int32)),
                options: Vec::new(),
            },
            Field {
                name: "active".to_string(),
                number: NumberValue::DecimalInt(3),
                label: FieldLabel::Required,
                typ: FieldType::Bool,
                options: Vec::new(),
            },
        ];
        let mut proto_file = ProtoFile::new();
        proto_file.messages.push(message);

        assert_eq!(
            generate_zod_schemas(&[proto_file]),
            "import { z } from \"zod\";\n\nconst Example = z.object({\n  names: z.array(z.string()),\n  labels: z.record(z.string(), z.number().int()).optional(),\n  active: z.boolean(),\n});\n"
        );
    }
}
