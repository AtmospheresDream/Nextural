def numeric: try tonumber catch null;
def attributes:
    [match("([[:alnum:]_:.-]+)\\s*=\\s*([\"'])([^<>\"']*)\\2"; "g")
     | {key:.captures[0].string,value:.captures[2].string}] | from_entries;
def brute: ascii_downcase | test("^(class )?(xbrute|beast_brute)$");
def actor:
    (.tag|brute) or ([.fields.class, .fields.type, .fields.name, .fields.kind, .fields.classname, .fields.act_type | select(type=="string") | brute] | any);
reduce (scan("<[^>]+>|[^<>]+")) as $token
    ({stack:[], readings:[]};
     if $token|startswith("<?") or startswith("<!") then .
     elif $token|startswith("</") then
         if (.stack|length)>0 then
             .stack[-1] as $node | .stack |= .[:-1] |
             if ($node|actor) and $node.fields.dmg != null then
                 .readings += [($node.fields.dmg|numeric)]
             else . end |
             if (.stack|length)>0 and $node.text!="" then
                 .stack[-1].fields[$node.tag]=$node.text
             else . end
         else . end
     elif $token|startswith("<") then
         {tag:($token|capture("^<(?<t>[^ /\\s>]+)").t),fields:($token|attributes),text:""} as $node |
         if $token|endswith("/>") then
             if ($node|actor) and $node.fields.dmg!=null then .readings += [($node.fields.dmg|numeric)] else . end
         else .stack+=[$node] end
     elif (.stack|length)>0 then
         .stack[-1].text += ($token | gsub("^\\s+|\\s+$";""))
     else . end)
| .readings
