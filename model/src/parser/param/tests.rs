use crate::{
    Arg, ArraySizedElement, Call, NumberEnumValue, OneOfValue, ParamItem, Since, StringEnumValue,
    Value, parser::param::try_optional,
};

#[test]
fn test_try_simple_line() {
    let line = "speed: [[Number]] - The speed of the vehicle.";
    let (param_item, errors) = ParamItem::parse("test", line).expect("Failed to parse simple line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "speed");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("The speed of the vehicle.")
    );

    let line = "x: [[Number]] in range -1..+1 - any other value returns [[NaN]]";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse simple line with range");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "x");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("any other value returns [[NaN]]")
    );
    assert_eq!(param_item.typ, Value::NumberRange(-1, 1));
}

#[test]
fn or() {
    let line = "return: [[String]] or [[Number]] - A string or number.";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse simple line with or");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(param_item.desc.as_deref(), Some("A string or number."));
    assert_eq!(
        param_item.typ,
        Value::OneOf(vec![
            OneOfValue {
                typ: Value::String,
                desc: None,
                since: None,
            },
            OneOfValue {
                typ: Value::Number,
                desc: None,
                since: None,
            }
        ])
    );
}

#[test]
fn array_of_or() {
    let line = "return: [[Array]] of [[String]]s or [[Number]]s - An array of strings or numbers.";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array of line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("An array of strings or numbers.")
    );
    assert_eq!(
        param_item.typ,
        Value::ArrayUnsized {
            value: Box::new(Value::OneOf(vec![
                OneOfValue {
                    typ: Value::String,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Number,
                    desc: None,
                    since: None,
                }
            ]))
        }
    );

    let line = "return: [[Array]] of [[Object]]s or [[Group]]s";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array of line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(param_item.desc.as_deref(), None);
    assert_eq!(
        param_item.typ,
        Value::ArrayUnsized {
            value: Box::new(Value::OneOf(vec![
                OneOfValue {
                    typ: Value::Object,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Group,
                    desc: None,
                    since: None,
                }
            ]))
        }
    );
}

#[test]
fn array_of_or_many() {
    let line = "return: [[Array]] of [[String]]s, [[Number]]s, [[Object]]s, [[Waypoint]]s, or [[Group]]s - An array of strings, numbers, objects, waypoints, or groups.";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array of line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("An array of strings, numbers, objects, waypoints, or groups.")
    );
    assert_eq!(
        param_item.typ,
        Value::ArrayUnsized {
            value: Box::new(Value::OneOf(vec![
                OneOfValue {
                    typ: Value::String,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Number,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Object,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Waypoint,
                    desc: None,
                    since: None,
                },
                OneOfValue {
                    typ: Value::Group,
                    desc: None,
                    since: None,
                }
            ]))
        }
    );
}

#[test]
fn test_try_optional() {
    let line_with_default = "(Optional, default 10) The number of items.";
    let optional_value =
        try_optional(line_with_default).expect("Failed to parse optional with default");
    assert_eq!(
        optional_value,
        (Some("10".to_string()), "The number of items.".to_string())
    );

    let line_without_default = "(Optional) The name of the item.";
    let optional_value =
        try_optional(line_without_default).expect("Failed to parse optional without default");
    assert_eq!(optional_value, (None, "The name of the item.".to_string()));

    let non_optional_line = "The item's class name.";
    let optional_value = try_optional(non_optional_line);
    assert_eq!(optional_value, None);
}

#[test]
fn array_with() {
    let line = "return: [[Array]] with [condition, statement] - Details about the waypoint
* condition: [[String]]
* statement: [[String]]";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array with line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("Details about the waypoint")
    );
    assert_eq!(
        param_item.typ,
        Value::ArraySized(vec![
            ArraySizedElement {
                name: "condition".to_string(),
                typ: Value::String,
                optional: false,
                default: None,
                desc: None,
                since: None,
            },
            ArraySizedElement {
                name: "statement".to_string(),
                typ: Value::String,
                optional: false,
                default: None,
                desc: None,
                since: None,
            },
        ],)
    );

    let line = "return: [[Array]] with [ambientLife, ambientSound, windyCoef]
* ambientLife: [[Boolean]] 
* ambientSound: [[Boolean]]
* {{GVI|arma3|2.12|size= 0.75}} windyCoef: [[Number]] - see [[enableEnvironment]]";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array with line");
    assert_eq!(errors, vec![]);
    assert_eq!(
        param_item.typ,
        Value::ArraySized(vec![
            ArraySizedElement {
                name: "ambientLife".to_string(),
                typ: Value::Boolean,
                optional: false,
                default: None,
                desc: None,
                since: None,
            },
            ArraySizedElement {
                name: "ambientSound".to_string(),
                typ: Value::Boolean,
                optional: false,
                default: None,
                desc: None,
                since: None,
            },
            ArraySizedElement {
                name: "windyCoef".to_string(),
                typ: Value::Number,
                optional: false,
                default: None,
                desc: Some("see [[enableEnvironment]]".to_string()),
                since: Some(Since::arma3("2.12")),
            },
        ])
    );

    let line = "return: [[Array]] with [isMan, isAnimal]
* 0 - isMan: [[Boolean]] - [[true]] if the entity is a man
* 1 - isAnimal: [[Boolean]] - [[true]] if the entity is an animal";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array with indexed line");
    assert_eq!(errors, vec![]);
    assert_eq!(
        param_item.typ,
        Value::ArraySized(vec![
            ArraySizedElement {
                name: "isMan".to_string(),
                typ: Value::Boolean,
                optional: false,
                default: None,
                desc: Some("[[true]] if the entity is a man".to_string()),
                since: None,
            },
            ArraySizedElement {
                name: "isAnimal".to_string(),
                typ: Value::Boolean,
                optional: false,
                default: None,
                desc: Some("[[true]] if the entity is an animal".to_string()),
                since: None,
            },
        ])
    );

    let line = "retrun: [[Array]] of [[Array]]s with [prefix, version, isPatched, modIndex, hash]
* prefix: [[String]] - addon prefix
* version: [[String]] - addon revision version
* isPatched: [[Boolean]] - [[true]] if patching is enabled and this addon is being patched 
* {{GVI|arma3|2.14|size= 0.75}} modIndex: [[Number]] - index of mod in [[getLoadedModsInfo]] array. -1 if not found.
* {{GVI|arma3|2.14|size= 0.75}} hash: [[String]] - hash of the addon PBO file.";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse nested array with line");
    assert_eq!(errors, vec![]);
    assert_eq!(
        param_item.typ,
        Value::ArrayUnsized {
            value: Box::new(Value::ArraySized(vec![
                ArraySizedElement {
                    name: "prefix".to_string(),
                    typ: Value::String,
                    optional: false,
                    default: None,
                    desc: Some("addon prefix".to_string()),
                    since: None,
                },
                ArraySizedElement {
                    name: "version".to_string(),
                    typ: Value::String,
                    optional: false,
                    default: None,
                    desc: Some("addon revision version".to_string()),
                    since: None,
                },
                ArraySizedElement {
                    name: "isPatched".to_string(),
                    typ: Value::Boolean,
                    optional: false,
                    default: None,
                    desc: Some(
                        "[[true]] if patching is enabled and this addon is being patched"
                            .to_string()
                    ),
                    since: None,
                },
                ArraySizedElement {
                    name: "modIndex".to_string(),
                    typ: Value::Number,
                    optional: false,
                    default: None,
                    desc: Some(
                        "index of mod in [[getLoadedModsInfo]] array. -1 if not found.".to_string()
                    ),
                    since: Some(Since::arma3("2.14")),
                },
                ArraySizedElement {
                    name: "hash".to_string(),
                    typ: Value::String,
                    optional: false,
                    default: None,
                    desc: Some("hash of the addon PBO file.".to_string()),
                    since: Some(Since::arma3("2.14")),
                },
            ]))
        }
    );
}

#[test]
fn array_with_columns() {
    let line = "return: [[Array]] with [rainDropTexture, texDropCount, minRainDensity, effectRadius, windCoef, dropSpeed, rndSpeed, rndDir, dropWidth, dropHeight, dropColor, lumSunFront, lumSunBack, refractCoef, refractSaturation, snow, dropColorStrong]
{{Columns|4|
* rainDropTexture: [[String]]
* texDropCount: [[Number]]
* minRainDensity: [[Number]]
* effectRadius: [[Number]]
* windCoef: [[Number]]
* dropSpeed: [[Number]]
* rndSpeed: [[Number]]
* rndDir: [[Number]]
* dropWidth: [[Number]]
* dropHeight: [[Number]]
* dropColor: [[Color|Color (RGBA)]]
* lumSunFront: [[Number]]
* lumSunBack: [[Number]]
* refractCoef: [[Number]]
* refractSaturation: [[Number]]
* snow: [[Boolean]]
* dropColorStrong: [[Boolean]]
}}";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array with columns line");
    assert_eq!(errors, vec![]);
    let Value::ArraySized(items) = param_item.typ else {
        panic!("Expected ArraySized");
    };
    assert_eq!(items.len(), 17);
    assert_eq!(items[0].name, "rainDropTexture");
    assert_eq!(items[13].name, "refractCoef");
}

#[test]
fn array_with_default() {
    let line = "args: [[Array]] with [setIsSanta, setIsGhost]
* setIsSanta: [[Boolean]] - (Optional, default [[false]]) Set to [[true]] to make the entity a Santa.
* setIsGhost: [[Boolean]] - (Optional, default [[false]]) Set to [[true]] to make the entity a ghost.";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse array with indexed line");
    assert_eq!(errors, vec![]);
    assert_eq!(
        param_item.typ,
        Value::ArraySized(vec![
            ArraySizedElement {
                name: "setIsSanta".to_string(),
                typ: Value::Boolean,
                optional: true,
                default: Some("false".to_string()),
                desc: Some("Set to [[true]] to make the entity a Santa.".to_string()),
                since: None,
            },
            ArraySizedElement {
                name: "setIsGhost".to_string(),
                typ: Value::Boolean,
                optional: true,
                default: Some("false".to_string()),
                desc: Some("Set to [[true]] to make the entity a ghost.".to_string()),
                since: None,
            },
        ])
    );
}

#[test]
fn array_with_nested_array_with() {
    let line = "return: [[Array]] of [[Array]]s with [magazineName, muzzleName, id, ammoCount]
* magazineName: [[String]]
* muzzleName: [[String]]
* id: [[Array]] with [itemWorldID, creatorID]
** itemWorldID: [[Number]] - unique ID of the item in the world
** creatorID: [[Number]] - unique ID of the player who created the item
* ammoCount: [[Number]] magazine ammo";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse nested array with array with line");
    assert_eq!(errors, vec![]);
    assert_eq!(
        param_item.typ,
        Value::ArrayUnsized {
            value: Box::new(Value::ArraySized(vec![
                ArraySizedElement {
                    name: "magazineName".to_string(),
                    typ: Value::String,
                    optional: false,
                    default: None,
                    desc: None,
                    since: None,
                },
                ArraySizedElement {
                    name: "muzzleName".to_string(),
                    typ: Value::String,
                    optional: false,
                    default: None,
                    desc: None,
                    since: None,
                },
                ArraySizedElement {
                    name: "id".to_string(),
                    typ: Value::ArraySized(vec![
                        ArraySizedElement {
                            name: "itemWorldID".to_string(),
                            typ: Value::Number,
                            optional: false,
                            default: None,
                            desc: Some("unique ID of the item in the world".to_string()),
                            since: None,
                        },
                        ArraySizedElement {
                            name: "creatorID".to_string(),
                            typ: Value::Number,
                            optional: false,
                            default: None,
                            desc: Some("unique ID of the player who created the item".to_string()),
                            since: None,
                        },
                    ]),
                    optional: false,
                    default: None,
                    desc: None,
                    since: None,
                },
                ArraySizedElement {
                    name: "ammoCount".to_string(),
                    typ: Value::Number,
                    optional: false,
                    default: None,
                    desc: Some("magazine ammo".to_string()),
                    since: None,
                },
            ]))
        }
    );
}

#[test]
fn number_enum() {
    let line = "return: [[Number]] - admin state of given client:
* 0 - client is not an admin
* 1 - client is admin that is [[Arma 3: Server Config File#Voted_In_Admin|voted in]]
* 2 - client is admin that is [[Arma 3: Server Config File#Logged_In_Admin|logged in]]";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse number enum return");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("admin state of given client")
    );
    assert_eq!(
        param_item.typ,
        Value::NumberEnum(vec![
            NumberEnumValue {
                value: 0,
                desc: Some("client is not an admin".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 1,
                desc: Some("client is admin that is voted in".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 2,
                desc: Some("client is admin that is logged in".to_string()),
                since: None,
            },
        ])
    );

    let line = "index: [[Number]] - from 1 to 10

* 1 - Alpha (key 1)
* 2 - Bravo (key 2)
* 3 - Charlie (key 3)
* 4 - Delta (key 4)
* 5 - Echo (key 5)
* 6 - Foxtrot (key 6)
* 7 - Golf (key 7)
* 8 - Hotel (key 8)
* 9 - India (key 9)
* 10 - Juliet (key 0)";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse number enum index");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "index");
    assert_eq!(param_item.desc.as_deref(), Some("from 1 to 10"));
    assert_eq!(
        param_item.typ,
        Value::NumberEnum(vec![
            NumberEnumValue {
                value: 1,
                desc: Some("Alpha (key 1)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 2,
                desc: Some("Bravo (key 2)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 3,
                desc: Some("Charlie (key 3)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 4,
                desc: Some("Delta (key 4)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 5,
                desc: Some("Echo (key 5)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 6,
                desc: Some("Foxtrot (key 6)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 7,
                desc: Some("Golf (key 7)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 8,
                desc: Some("Hotel (key 8)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 9,
                desc: Some("India (key 9)".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 10,
                desc: Some("Juliet (key 0)".to_string()),
                since: None,
            },
        ])
    );
}

#[test]
fn string_enum() {
    let line = r#"shape: [[String]] - the shape, can be one of:
* {{hl|"ICON"}}
* {{hl|"RECTANGLE"}}
* {{hl|"ELLIPSE"}}
* {{GVI|arma3|1.60|size= 0.75}} {{hl|"POLYLINE"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"TRIANGLE"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"PENTAGON"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"HEXAGON"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"HEPTAGON"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"OCTAGON"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"NONAGON"}}
* {{GVI|arma3|2.20|size= 0.75}} {{hl|"DECAGON"}}"#;
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse string enum line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "shape");
    assert_eq!(param_item.desc, Some("the shape".to_string()));
    assert_eq!(
        param_item.typ,
        Value::StringEnum(vec![
            StringEnumValue {
                value: "ICON".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "RECTANGLE".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "ELLIPSE".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "POLYLINE".to_string(),
                desc: None,
                since: Some(Since::arma3("1.60")),
            },
            StringEnumValue {
                value: "TRIANGLE".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "PENTAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "HEXAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "HEPTAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "OCTAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "NONAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
            StringEnumValue {
                value: "DECAGON".to_string(),
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
        ])
    );

    let line = r#"return: [[String]] - unit behaviour - one of:
{{Columns|2|
* "CARELESS"
* "SAFE"
* "AWARE"
* "COMBAT"
* "STEALTH"
* "ERROR" - when not available
}}"#;
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse string enum with columns line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "return");
    assert_eq!(param_item.desc, Some("unit behaviour".to_string()));
    assert_eq!(
        param_item.typ,
        Value::StringEnum(vec![
            StringEnumValue {
                value: "CARELESS".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "SAFE".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "AWARE".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "COMBAT".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "STEALTH".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "ERROR".to_string(),
                desc: Some("when not available".to_string()),
                since: None,
            },
        ])
    );

    let line = r#"toneName: [[String]] - can be one of:
* "Arma"
* "Filmic"
* "Reinhard""#;
    let (param_item, errors) = ParamItem::parse("test", line)
        .expect("Failed to parse string enum with incomplete list line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "toneName");
    assert_eq!(param_item.desc, None);
    assert_eq!(
        param_item.typ,
        Value::StringEnum(vec![
            StringEnumValue {
                value: "Arma".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "Filmic".to_string(),
                desc: None,
                since: None,
            },
            StringEnumValue {
                value: "Reinhard".to_string(),
                desc: None,
                since: None,
            },
        ])
    );
}

#[test]
fn multiple_type_enum() {
    let line = r#"mode: [[Number]] or [[String]] - can be one of the following:
* 0 / "AUTO" - control position (x, y, w, h) is always rounded to whole pixels (game default)
* 1 / "ON" - control position (x, y, w, h) is rounded to whole pixels only when not animating
* 2 / "OFF" - control position (x, y, w, h) is always precise, no pixel rounding applies here"#;
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse multiple type enum line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "mode");
    assert_eq!(
        param_item.desc.as_deref(),
        Some("can be one of the following")
    );
    assert_eq!(
        param_item.typ,
        Value::OneOf(vec![
            OneOfValue {
                typ: Value::NumberEnum(vec![
                    NumberEnumValue {
                        value: 0,
                        desc: Some("control position (x, y, w, h) is always rounded to whole pixels (game default)".to_string()),
                        since: None,
                    },
                    NumberEnumValue {
                        value: 1,
                        desc: Some("control position (x, y, w, h) is rounded to whole pixels only when not animating".to_string()),
                        since: None,
                    },
                    NumberEnumValue {
                        value: 2,
                        desc: Some("control position (x, y, w, h) is always precise, no pixel rounding applies here".to_string()),
                        since: None,
                    },
                ]),
                desc: None,
                since: None,
            },
            OneOfValue {
                typ: Value::StringEnum(vec![
                    StringEnumValue {
                        value: "AUTO".to_string(),
                        desc: Some("control position (x, y, w, h) is always rounded to whole pixels (game default)".to_string()),
                        since: None,
                    },
                    StringEnumValue {
                        value: "ON".to_string(),
                        desc: Some("control position (x, y, w, h) is rounded to whole pixels only when not animating".to_string()),
                        since: None,
                    },
                    StringEnumValue {
                        value: "OFF".to_string(),
                        desc: Some("control position (x, y, w, h) is always precise, no pixel rounding applies here".to_string()),
                        since: None,
                    },
                ]),
                desc: None,
                since: None,
            },
        ])
    );

    let line = r"isSpeech: [[Boolean]] or {{GVI|arma3|2.04|size= 0.75}} [[Number]] - (Optional, default [[false]])
* 0/[[false]] = play as sound ([[fadeSound]] applies)
* 1/[[true]] = play as speech ([[fadeSpeech]] applies), filters are not applied to it (i.e. house or vehicle interior one)
* 2 = play as sound ([[fadeSound]] applies) without interior/vehicle muffling";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse multiple type enum line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "isSpeech");
    assert_eq!(param_item.desc, None);
    assert!(param_item.optional);
    assert_eq!(param_item.default.as_deref(), Some("false"));
    assert_eq!(
        param_item.typ,
        Value::OneOf(vec![
            OneOfValue {
                typ: Value::Boolean,
                desc: Some("0/[[false]] = play as sound ([[fadeSound]] applies)\n1/[[true]] = play as speech ([[fadeSpeech]] applies), filters are not applied to it (i.e. house or vehicle interior one)\n2 = play as sound ([[fadeSound]] applies) without interior/vehicle muffling".to_string()),
                since: None,
            },
            OneOfValue {
                typ: Value::NumberEnum(vec![
                    NumberEnumValue {
                        value: 0,
                        desc: Some("play as sound ([[fadeSound]] applies)".to_string()),
                        since: None,
                    },
                    NumberEnumValue {
                        value: 1,
                        desc: Some("play as speech ([[fadeSpeech]] applies), filters are not applied to it (i.e. house or vehicle interior one)".to_string()),
                        since: None,
                    },
                    NumberEnumValue {
                        value: 2,
                        desc: Some("play as sound ([[fadeSound]] applies) without interior/vehicle muffling".to_string()),
                        since: None,
                    },
                ]),
                desc: None,
                since: Some(Since::arma3("2.04")),
            },
        ])
    );
}

#[test]
fn extra_description() {
    let line = r#"killer: [[Object]] - (Optional, default [[objNull]]) the entity that caused the damage. If the damage leads to the death of the unit, the killer will be used as the object that caused the kill.
* it can be used to show "killed by player" in debriefing statistics and kill messages in the chat (if death messages are enabled).
* it will alter the killer's [[rating]] as if the killer directly killed the unit.
* it will be listed as <sqf inline>_killer</sqf> parameter in the [[Arma 3: Event Handlers#Killed|Killed]] event handler."#;
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse line with extra description");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "killer");
    assert_eq!(
        param_item.desc,
        Some("the entity that caused the damage. If the damage leads to the death of the unit, the killer will be used as the object that caused the kill.\n* it can be used to show \"killed by player\" in debriefing statistics and kill messages in the chat (if death messages are enabled).\n* it will alter the killer's [[rating]] as if the killer directly killed the unit.\n* it will be listed as <sqf inline>_killer</sqf> parameter in the [[Arma 3: Event Handlers#Killed|Killed]] event handler.".to_string())
    );

    let line = r#"texture: [[String]] - flag texture. If texture is {{hl|""}}, flag is not drawn. Custom texture can be used:
* Prior {{arma3}}: Dimension 200x200, file extension .jpg
* Since {{arma3}}: Dimension 512×256, file extension .paa"#;
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse line with extra description");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "texture");
    assert_eq!(
        param_item.desc,
        Some("flag texture. If texture is {{hl|\"\"}}, flag is not drawn. Custom texture can be used:\n* Prior {{arma3}}: Dimension 200x200, file extension .jpg\n* Since {{arma3}}: Dimension 512×256, file extension .paa".to_string())
    );
}

#[test]
fn or_array_of() {
    let line = "thenCode: [[Code]] or [[Array]] of [[Code]]:
* [[Code]] - code block to execute if ''ifType''<nowiki/>'s condition is [[true]]
* [[Array]] of [[Code]] - array of two [[Code]] elements in format [thenCode, elseCode]; see {{Link|#Example 3}}";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse or array of line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "thenCode");
    // the descriptions belong to each alternative
    assert_eq!(param_item.desc.as_deref(), None);
    assert_eq!(
        param_item.typ,
        Value::OneOf(vec![
            OneOfValue {
                typ: Value::Code,
                desc: Some("code block to execute if ''ifType''<nowiki/>'s condition is [[true]]".to_string()),
                since: None,
            },
            OneOfValue {
                typ: Value::ArrayUnsized {
                    value: Box::new(Value::Code),
                },
                desc: Some("array of two [[Code]] elements in format [thenCode, elseCode]; see {{Link|#Example 3}}".to_string()),
                since: None,
            },
        ])
    );
}

#[test]
fn or_with_bullets() {
    let line = r"expression: [[Code]] or [[String]] - expression that will be executed in [[missionNamespace]] when event handler fires.
* If the event handler has some data to return upon activation they are stored in the {{hl|_this}} variable
* {{GVI|arma3|1.64|size= 0.75}} the event handler's handle is stored in {{hl|_thisEventHandler}} variable and is available during event handler code execution
* {{GVI|arma3|2.04|size= 0.75}} it is possible to pass additional arguments to the EH code via optional param. The ''args'' are stored in {{hl|_thisArgs}} variable
{{Feature|important|Only arguments of simple types get proper serialization. [[Object]]s, [[Group]]s etc will not serialize and appear as NULLs on game load.}}
* {{GVI|arma3|2.06|size= 0.75}} the event's name is available from {{hl|_thisEvent}} variable";
    let (param_item, errors) =
        ParamItem::parse("test", line).expect("Failed to parse or with bullets line");
    assert_eq!(errors, vec![]);
    assert_eq!(param_item.name, "expression");
    assert_eq!(
        param_item.desc.as_deref(),
        Some(
            "expression that will be executed in [[missionNamespace]] when event handler fires.\n* If the event handler has some data to return upon activation they are stored in the {{hl|_this}} variable\n* {{GVI|arma3|1.64|size= 0.75}} the event handler's handle is stored in {{hl|_thisEventHandler}} variable and is available during event handler code execution\n* {{GVI|arma3|2.04|size= 0.75}} it is possible to pass additional arguments to the EH code via optional param. The ''args'' are stored in {{hl|_thisArgs}} variable\n{{Feature|important|Only arguments of simple types get proper serialization. [[Object]]s, [[Group]]s etc will not serialize and appear as NULLs on game load.}}\n* {{GVI|arma3|2.06|size= 0.75}} the event's name is available from {{hl|_thisEvent}} variable"
        )
    );
    assert_eq!(
        param_item.typ,
        Value::OneOf(vec![
            OneOfValue {
                typ: Value::Code,
                desc: None,
                since: None,
            },
            OneOfValue {
                typ: Value::String,
                desc: None,
                since: None,
            },
        ])
    );
}

#[test]
fn parse() {
    assert_eq!(
        Call::parse_params("[idc, path, name]").expect("Invalid parameters"),
        Arg::Array(vec![
            Arg::Item("idc".to_string()),
            Arg::Item("path".to_string()),
            Arg::Item("name".to_string())
        ])
    );
    assert_eq!(
        Call::parse_params("[idc, [row, column], colour]").expect("Invalid parameters"),
        Arg::Array(vec![
            Arg::Item("idc".to_string()),
            Arg::Array(vec![
                Arg::Item("row".to_string()),
                Arg::Item("column".to_string())
            ]),
            Arg::Item("colour".to_string())
        ])
    );
    assert_eq!(
        Call::parse_params("[[row, column], colour]").expect("Invalid parameters"),
        Arg::Array(vec![
            Arg::Array(vec![
                Arg::Item("row".to_string()),
                Arg::Item("column".to_string())
            ]),
            Arg::Item("colour".to_string())
        ])
    );
}

#[test]
fn shape_in_description_typed_by_bullets() {
    let (item, _) = ParamItem::parse(
        "kbReact",
        "argumentArrayN: [[Array]] - (Optional) in format [argumentName, argumentValue]:\n* argumentName: [[String]]\n* argumentValue: [[Code]] - code",
    )
    .expect("parses");
    assert!(item.optional());
    let Value::ArraySized(elements) = item.typ() else {
        panic!("not a shape: {:?}", item.typ());
    };
    assert_eq!(elements[0].typ, Value::String);
    assert_eq!(elements[1].typ, Value::Code);
    // a bullet that names no element: the shape stays untyped, not unknown
    let (item, _) = ParamItem::parse(
        "x",
        "r: [[Array]] - in format [a, b]:\n* a: [[String]]\n* c: [[Code]]",
    )
    .expect("parses");
    assert!(!item.has_unknown_type());
}

#[test]
fn array_option_typed_by_its_bullet() {
    let (item, _) = ParamItem::parse(
        "remoteExec",
        "targets: [[Object]] or [[Array]] - (Optional, default 0)\n* [[Object]] - where it is local\n* [[Array]] of [[Object]]s or [[Side]]s - any of the above",
    )
    .expect("parses");
    let Value::OneOf(options) = item.typ() else {
        panic!("not one of: {:?}", item.typ());
    };
    assert!(
        matches!(&options[1].typ, Value::ArrayUnsized { value } if matches!(**value, Value::OneOf(_)))
    );
    // under a plain array, bullets say what the elements can be
    let (item, _) = ParamItem::parse(
        "x",
        "areas: [[Array]] - areas, can be one of:\n* [[Array]] of [[Number]]s - corners\n* [[Object]] - trigger",
    )
    .expect("parses");
    assert!(matches!(item.typ(), Value::ArrayUnsized { value } if **value == Value::Anything));
}

#[test]
fn enum_under_array_element() {
    let (item, _) = ParamItem::parse(
        "BIS_fnc_spawnObjects",
        "position: [[Array]] with [referenceObject, placement]\n* referenceObject: [[Object]]\n* {{GVI|arma3|2.18|size= 0.75}} placement: [[String]] - (Optional, default \"TOP\") can be:\n** \"BOTTOM\" - at the bottom of the object\n** \"TOP\" - top of the object's bounding box",
    )
    .expect("parses");
    let Value::ArraySized(elements) = item.typ() else {
        panic!("not a shape: {:?}", item.typ());
    };
    assert_eq!(elements[1].name, "placement");
    assert!(elements[1].since.is_some());
    assert!(matches!(&elements[1].typ, Value::StringEnum(values) if values.len() == 2));
}

fn parse_item(line: &str) -> ParamItem {
    let (item, errors) = ParamItem::parse("test", line).expect("parses");
    assert_eq!(errors, vec![]);
    item
}

#[test]
fn number_enum_needs_every_value() {
    // setTerrainGrid: 12.5 does not fit the enum, so it is any number
    let item = parse_item(
        "grid: [[Number]] - the supported resolutions are:
* 50 - smoothest, less lag
* 12.5 - default in single player
* 6.25",
    );
    assert_eq!(item.typ, Value::Number);
    assert!(item.desc.is_some_and(|d| d.contains("12.5")));

    // forceUnicode, magazinesAmmoFull: `&nbsp;` to align, ` = `, no description
    let item = parse_item(
        "mode: [[Number]] - mode of operation:
* -1 = resets the flag
* &nbsp;0 - sets the flag
* {{GVI|arma3|2.20|size= 0.75}} 1",
    );
    let Value::NumberEnum(values) = item.typ else {
        panic!("not an enum: {:?}", item.typ);
    };
    assert_eq!(
        values,
        [
            NumberEnumValue {
                value: -1,
                desc: Some("resets the flag".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 0,
                desc: Some("sets the flag".to_string()),
                since: None,
            },
            NumberEnumValue {
                value: 1,
                desc: None,
                since: Some(Since::arma3("2.20")),
            },
        ]
    );
}

#[test]
fn optional_before_a_list() {
    for (line, default, desc) in [
        (
            "mode: [[Number]] - (Optional, default 1) what to do, can be:\n* 0 - nothing\n* 1 - add",
            Some("1"),
            Some("what to do, can be"),
        ),
        ("flags: [[Number]] - (Optional)\n* 1 - WATER", None, None),
        (
            "speed: [[Boolean]] or [[Number]] - (Optional, default [[false]])\n* [[Boolean]] - instant\n* [[Number]] - speed",
            Some("false"),
            Some("* [[Boolean]] - instant\n* [[Number]] - speed"),
        ),
        (
            "public: [[Boolean]], [[Number]] or [[Array]] of [[Number]]s - (Optional, default [[false]]) can be one of:\n* [[Boolean]] - everyone\n* [[Number]] - one client\n* [[Array]] of [[Number]]s - clients",
            Some("false"),
            Some("everyone\none client\n[[Array]] of [[Number]]s - clients"),
        ),
        // the type goes on before the marker
        (
            "targets: [[Array]] of these - (Optional, default 0) where to run",
            Some("0"),
            Some("of these - where to run"),
        ),
    ] {
        let item = parse_item(line);
        assert!(item.optional, "{line}");
        assert_eq!(item.default.as_deref(), default, "{line}");
        assert_eq!(item.desc.as_deref(), desc, "{line}");
    }
}

#[test]
fn two_types_are_not_always_a_pair_of_enums() {
    // BIS_fnc_exportCfgVehiclesAssetDB: the slash is in the description
    let item = parse_item(
        "side: [[Array]] or [[Number]]s - the sides, can be:
* 0: OPFOR / CSAT
* 1: BLUFOR / NATO",
    );
    let Value::OneOf(options) = item.typ else {
        panic!("not a choice: {:?}", item.typ);
    };
    assert_eq!(options.len(), 2);
    assert_eq!(options[1].typ, Value::Number);
}
