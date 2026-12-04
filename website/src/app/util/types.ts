/** What the type pages say about each data type, by its id (a `Value` variant). */
export interface TypeInfo {
    name: string;
    /** one line, shown in lists and tooltips */
    summary: string;
    /** more detail, as HTML-free text paragraphs */
    details?: string[];
    /** the BI wiki page */
    wiki: string;
    /** example values */
    examples?: string[];
    related?: string[];
    group: 'Basic' | 'Arrays' | 'Positions' | 'Game' | 'UI' | 'Control flow' | 'Special';
}

const pos = (name: string, ref: string, summary: string): TypeInfo => ({
    name: `Position (${name})`,
    summary,
    wiki: `Position#${ref}`,
    examples: ['[1234.5, 2345.6, 0]'],
    related: ['Position', 'Position3dAGL', 'Position3dASL', 'Position3dATL', 'Position3dWorld'],
    group: 'Positions',
});

export const TYPES: Record<string, TypeInfo> = {
    Anything: { name: 'Anything', summary: 'Any value of any type.', wiki: 'Anything', group: 'Special', details: ['Used where a command accepts or returns values of more than one type, or where the type is not documented.'] },
    Nothing: { name: 'Nothing', summary: 'No value: nil.', wiki: 'Nothing', group: 'Special', details: ['A command that returns Nothing is used for its effect. As an argument, nil is accepted where a parameter is not used.'], examples: ['nil'] },
    Boolean: { name: 'Boolean', summary: 'true or false.', wiki: 'Boolean', group: 'Basic', examples: ['true', 'false', 'alive player'] },
    Number: { name: 'Number', summary: 'A number: integers and floating-point values share one type (Scalar).', wiki: 'Number', group: 'Basic', examples: ['1', '-0.5', '1e3', '0xFF'], details: ['Numbers are single-precision floating point. Some parameters only accept a set of values or a range; those are listed with the parameter.'] },
    String: { name: 'String', summary: 'Text, in double or single quotes.', wiki: 'String', group: 'Basic', examples: ['"text"', "'text'", '"a ""quoted"" word"'], details: ['Some parameters only accept a set of values; those are listed with the parameter.'] },
    Code: { name: 'Code', summary: 'A block of code in curly braces, run with call, spawn and many commands.', wiki: 'Code', group: 'Basic', examples: ['{ hint "hello" }'], related: ['ScriptHandle'] },
    Array: { name: 'Array', summary: 'An ordered list of values of any types.', wiki: 'Array', group: 'Arrays', examples: ['[]', '[1, "two", player]'], details: ['Many parameters expect an array with a fixed set of elements; the parameter lists them. Arrays are passed by reference.'], related: ['HashMap'] },
    ArrayDate: { name: 'Date', summary: 'An array [year, month, day, hour, minute].', wiki: 'Date', group: 'Arrays', examples: ['[2035, 6, 24, 8, 0]'] },
    ArrayColor: { name: 'Color', summary: 'An array of color channels from 0 to 1: [r, g, b] or [r, g, b, a].', wiki: 'Color', group: 'Arrays', examples: ['[1, 0, 0, 1]'], related: ['ArrayColorRgb', 'ArrayColorRgba'] },
    ArrayColorRgb: { name: 'Color (RGB)', summary: 'An array [r, g, b], channels from 0 to 1.', wiki: 'Color', group: 'Arrays', examples: ['[1, 0.5, 0]'], related: ['ArrayColor', 'ArrayColorRgba'] },
    ArrayColorRgba: { name: 'Color (RGBA)', summary: 'An array [r, g, b, a], channels from 0 to 1.', wiki: 'Color', group: 'Arrays', examples: ['[1, 0.5, 0, 1]'], related: ['ArrayColor', 'ArrayColorRgb'] },
    ArrayEdenEntities: { name: 'Array of Eden Entities', summary: 'An array of Eden Editor entities.', wiki: 'Array_of_Eden_Entities', group: 'Arrays', related: ['EdenEntity'] },
    UnitLoadoutArray: { name: 'Unit Loadout Array', summary: 'The nested array returned by getUnitLoadout: weapons, containers and items.', wiki: 'Unit_Loadout_Array', group: 'Arrays' },
    ParticleArray: { name: 'Particle Array', summary: 'The array of parameters that describes a particle effect.', wiki: 'ParticleArray', group: 'Arrays' },
    TurretPath: { name: 'Turret Path', summary: 'An array of indices to a vehicle turret: [-1] is the driver, [0] the first turret, [0, 0] its first sub-turret.', wiki: 'Turret_Path', group: 'Arrays', examples: ['[-1]', '[0]', '[0, 1]'] },
    TreeViewPath: { name: 'Tree View Path', summary: 'An array of indices to an item of a tree view control.', wiki: 'Arma_3:_Tree_View_Path', group: 'UI', examples: ['[0, 2, 1]'], related: ['Control'] },
    Vector: { name: 'Vector', summary: 'An array of numbers describing a direction and magnitude.', wiki: 'Vector', group: 'Positions', related: ['Vector2d', 'Vector3d'] },
    Vector2d: { name: 'Vector 2D', summary: 'An array [x, y].', wiki: 'Vector2D', group: 'Positions', examples: ['[0, 1]'], related: ['Vector3d'] },
    Vector3d: { name: 'Vector 3D', summary: 'An array [x, y, z].', wiki: 'Vector3D', group: 'Positions', examples: ['[0, 0, 1]'], related: ['Vector2d'] },
    Position: { name: 'Position', summary: 'A position, [x, y] or [x, y, z]; which height z is relative to depends on the command.', wiki: 'Position', group: 'Positions', examples: ['[1234, 2345]', '[1234, 2345, 0]'], related: ['Position2d', 'Position3d', 'Position3dAGL', 'Position3dASL', 'Position3dATL', 'Position3dWorld'] },
    Position2d: { name: 'Position (2D)', summary: 'An array [x, y] on the map.', wiki: 'Position#Position2D', group: 'Positions', examples: ['[1234, 2345]'], related: ['Position'] },
    Position3d: { name: 'Position (3D)', summary: 'An array [x, y, z].', wiki: 'Position#Position3D', group: 'Positions', examples: ['[1234, 2345, 0]'], related: ['Position'] },
    Position3dAGL: pos('AGL', 'PositionAGL', 'Above Ground Level: z is the height above the terrain, or above the sea surface over water.'),
    Position3dAGLS: pos('AGLS', 'PositionAGLS', 'Above Ground Level, Surface: z is the height above the surface below, which can be a building floor.'),
    Position3dASL: pos('ASL', 'PositionASL', 'Above Sea Level: z is the height above the sea level, which does not move with waves.'),
    Position3dASLW: pos('ASLW', 'PositionASLW', 'Above Sea Level, Waves: z is the height above the current sea surface.'),
    Position3dATL: pos('ATL', 'PositionATL', 'Above Terrain Level: z is the height above the terrain, also over water.'),
    Position3dRelative: pos('Relative', 'PositionRelative', 'Relative to an object: [x, y, z] in its model space.'),
    Position3dWorld: pos('World', 'PositionWorld', 'Like ASL, but to the model center of an object rather than its land contact.'),
    Object: { name: 'Object', summary: 'An entity in the world: a unit, vehicle, building, logic or other object.', wiki: 'Object', group: 'Game', examples: ['player', 'vehicle player', 'objNull'], related: ['Group', 'NetObject'] },
    NetObject: { name: 'Net Object', summary: 'The network representation of an object.', wiki: 'netObjNull', group: 'Game', related: ['Object'] },
    Group: { name: 'Group', summary: 'A group of units.', wiki: 'Group', group: 'Game', examples: ['group player', 'grpNull'], related: ['Object', 'Side', 'Waypoint'] },
    Side: { name: 'Side', summary: 'A faction side: west, east, independent, civilian and others.', wiki: 'Side', group: 'Game', examples: ['west', 'side player', 'sideUnknown'], related: ['Group'] },
    Waypoint: { name: 'Waypoint', summary: 'An array [group, index] identifying a waypoint of a group.', wiki: 'Waypoint', group: 'Game', examples: ['[group player, 1]'], related: ['Group'] },
    Location: { name: 'Location', summary: 'A named area of the map, such as a town.', wiki: 'Location', group: 'Game', examples: ['locationNull'] },
    Task: { name: 'Task', summary: 'A task of the task system.', wiki: 'Task', group: 'Game', examples: ['taskNull'] },
    TeamMember: { name: 'Team Member', summary: 'An agent or a team of the team system.', wiki: 'Team_Member', group: 'Game', examples: ['teamMemberNull'] },
    DiaryRecord: { name: 'Diary Record', summary: 'An entry of the briefing and diary.', wiki: 'Diary_Record', group: 'Game', examples: ['diaryRecordNull'] },
    Config: { name: 'Config', summary: 'A config entry or class.', wiki: 'Config', group: 'Game', examples: ['configFile >> "CfgVehicles"', 'configNull'] },
    Namespace: { name: 'Namespace', summary: 'A variable space: missionNamespace, uiNamespace, profileNamespace and others.', wiki: 'Namespace', group: 'Game', examples: ['missionNamespace'] },
    HashMap: { name: 'HashMap', summary: 'A collection of key-value pairs.', wiki: 'HashMap', group: 'Arrays', examples: ['createHashMap', 'createHashMapFromArray [["a", 1]]'], related: ['HashMapKey', 'Array'] },
    HashMapKey: { name: 'HashMap Key', summary: 'A value usable as a HashMap key: Number, Boolean, String, Code, Side, Config, Namespace, NaN or Array.', wiki: 'HashMapKey', group: 'Special', related: ['HashMap'] },
    ScriptHandle: { name: 'Script Handle', summary: 'A handle to a spawned or executed script.', wiki: 'Script_Handle', group: 'Control flow', related: ['Code'] },
    StructuredText: { name: 'Structured Text', summary: 'Formatted text, made with parseText or composeText.', wiki: 'Structured_Text', group: 'UI', examples: ['parseText "<t color=\'#ff0000\'>red</t>"'] },
    Control: { name: 'Control', summary: 'A UI control: a button, list, map and so on.', wiki: 'Control', group: 'UI', examples: ['controlNull'], related: ['Display'] },
    Display: { name: 'Display', summary: 'A UI display: a dialog or screen holding controls.', wiki: 'Display', group: 'UI', examples: ['findDisplay 46', 'displayNull'], related: ['Control'] },
    EdenEntity: { name: 'Eden Entity', summary: 'An entity of the Eden Editor: an object, group, trigger, waypoint, marker or logic.', wiki: 'Eden_Entity', group: 'Game', related: ['ArrayEdenEntities', 'EdenID'] },
    EdenID: { name: 'Eden ID', summary: 'The unique number of an Eden Editor entity.', wiki: 'Eden_Entity', group: 'Game', related: ['EdenEntity'] },
    ExceptionHandle: { name: 'Exception Handle', summary: 'The value of try ... catch.', wiki: 'Exception_handling', group: 'Control flow' },
    IfType: { name: 'If Type', summary: 'The result of if, used with then and exitWith.', wiki: 'If_Type', group: 'Control flow' },
    ForType: { name: 'For Type', summary: 'The result of for, used with from, to, step and do.', wiki: 'For_Type', group: 'Control flow' },
    WhileType: { name: 'While Type', summary: 'The result of while, used with do.', wiki: 'While_Type', group: 'Control flow' },
    SwitchType: { name: 'Switch Type', summary: 'The result of switch, used with do.', wiki: 'Switch_Type', group: 'Control flow' },
    WithType: { name: 'With Type', summary: 'The result of with, used with do.', wiki: 'With_Type', group: 'Control flow' },
};

/** The type page a `Value` variant belongs to, if any. */
export function typeId(variant: string): string | null {
    switch (variant) {
        case 'ArraySized':
        case 'ArrayUnsized':
        case 'ArrayEmpty':
            return 'Array';
        case 'NumberEnum':
        case 'NumberRange':
            return 'Number';
        case 'StringEnum':
            return 'String';
        case 'HashMapUnknown':
        case 'HashMapKnownKeys':
            return 'HashMap';
        case 'Unknown':
            return null;
        default:
            return variant;
    }
}

export function typeName(id: string): string {
    return TYPES[id]?.name ?? id;
}
