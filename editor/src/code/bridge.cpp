#include "Luau/Autocomplete.h"
#include "Luau/BuiltinDefinitions.h"
#include "Luau/ConfigResolver.h"
#include "Luau/Error.h"
#include "Luau/FileResolver.h"
#include "Luau/Frontend.h"
#include "Luau/Lexer.h"
#include "Luau/ToString.h"

#include <cstdlib>
#include <cstring>
#include <memory>
#include <string>
#include <unordered_map>

using namespace Luau;

namespace
{

struct Files : FileResolver
{
    std::unordered_map<std::string, std::string> texts;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        auto found = texts.find(name);
        if (found == texts.end())
            return std::nullopt;
        return SourceCode{found->second, SourceCode::Module};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo*, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (auto text = expr->as<AstExprConstantString>())
        {
            std::string name(text->value.data, text->value.size);
            for (char& c : name)
                c = c >= 'A' && c <= 'Z' ? char(c + 32) : c;
            return ModuleInfo{name};
        }
        return std::nullopt;
    }
};

struct Rules : ConfigResolver
{
    Config config;

    Rules()
    {
        config.mode = Mode::Strict;
        config.parseOptions.captureComments = true;
        config.enabledLint.warningMask = 0;
        for (auto code : {LintWarning::Code_MultiLineStatement, LintWarning::Code_UnreachableCode, LintWarning::Code_ForRange,
                 LintWarning::Code_FormatString, LintWarning::Code_DuplicateFunction, LintWarning::Code_DuplicateCondition,
                 LintWarning::Code_MisleadingAndOr, LintWarning::Code_UninitializedLocal})
            config.enabledLint.enableWarning(code);
    }

    const Config& getConfig(const ModuleName&, const TypeCheckLimits&) const override
    {
        return config;
    }
};

FrontendOptions options()
{
    FrontendOptions out;
    out.retainFullTypeGraphs = true;
    out.runLintChecks = true;
    out.moduleTimeLimitSec = 2.0;
    return out;
}

struct Host
{
    Files files;
    Rules rules;
    Frontend frontend;

    Host()
        : frontend(SolverMode::New, &files, &rules, options())
    {
    }
};

std::string clean(std::string words)
{
    for (char& c : words)
        if (static_cast<unsigned char>(c) < 32)
            c = ' ';
    return words;
}

void put(std::string& out, const char* kind, const Location& at, std::initializer_list<std::string> words)
{
    out += kind;
    for (unsigned n : {at.begin.line, at.begin.column, at.end.line, at.end.column})
        out += '\t' + std::to_string(n);
    for (const std::string& word : words)
        out += '\t' + clean(word);
    out += '\n';
}

std::string name_of(TypeId type)
{
    return toString(follow(type));
}

void put(std::string& out, const TypeError& error, FileResolver* files)
{
    const Location& at = error.location;
    if (auto e = get_if<SyntaxError>(&error.data))
        put(out, "syntax", at, {e->message});
    else if (auto e = get_if<UnknownSymbol>(&error.data))
        put(out, "name", at, {e->name});
    else if (auto e = get_if<UnknownProperty>(&error.data))
        put(out, "part", at, {name_of(e->table), e->key});
    else if (auto e = get_if<UnknownPropButFoundLikeProp>(&error.data))
        put(out, "part", at, {name_of(e->table), e->key});
    else if (auto e = get_if<CountMismatch>(&error.data))
    {
        if (e->context == CountMismatch::Arg)
            put(out, "count", at, {std::to_string(e->expected), e->maximum ? std::to_string(*e->maximum) : "", std::to_string(e->actual)});
    }
    else if (auto e = get_if<TypeMismatch>(&error.data))
        put(out, "wrong", at, {name_of(e->wantedType), name_of(e->givenType)});
    else if (auto e = get_if<PropertyAccessViolation>(&error.data))
        put(out, "fixed", at, {name_of(e->table), e->key});
    else if (auto e = get_if<OptionalValueAccess>(&error.data))
        put(out, "nil", at, {name_of(e->optional)});
    else if (auto e = get_if<UnknownRequire>(&error.data))
        put(out, "file", at, {e->modulePath});
    else
        put(out, "other", at, {std::to_string(error.data.index()), toString(error, TypeErrorToStringOptions{files})});
}

char* give(const std::string& words)
{
    char* out = static_cast<char*>(malloc(words.size() + 1));
    if (out)
        memcpy(out, words.c_str(), words.size() + 1);
    return out;
}

template<typename F>
char* safely(F&& run)
{
    try
    {
        return give(run());
    }
    catch (...)
    {
        return nullptr;
    }
}

const char* kind_of(const AutocompleteEntry& entry)
{
    switch (entry.kind)
    {
    case AutocompleteEntryKind::Property:
        return "property";
    case AutocompleteEntryKind::Binding:
        return "binding";
    case AutocompleteEntryKind::Keyword:
        return "keyword";
    case AutocompleteEntryKind::String:
        return "string";
    case AutocompleteEntryKind::Type:
        return "type";
    case AutocompleteEntryKind::Module:
        return "module";
    default:
        return "";
    }
}

}

extern "C" size_t quarry_luau_decode(char* bytes, size_t size)
{
    try
    {
        std::string word(bytes, size);
        if (Lexer::fixupQuotedString(word) && word.size() <= size)
        {
            std::memcpy(bytes, word.data(), word.size());
            return word.size();
        }
    }
    catch (...)
    {
    }
    return size + 1;
}

extern "C" Host* quarry_luau_new(const char* words, size_t size)
{
    try
    {
        auto host = std::make_unique<Host>();
        Frontend& frontend = host->frontend;
        registerBuiltinGlobals(frontend, frontend.globals);
        auto made = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, {words, size}, "@nextural", false);
        if (!made.success)
            return nullptr;
        freeze(frontend.globals.globalTypes);
        return host.release();
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" void quarry_luau_free(Host* host)
{
    delete host;
}

extern "C" void quarry_luau_put(Host* host, const char* name, const char* words, size_t size)
{
    try
    {
        if (words)
            host->files.texts[name] = std::string(words, size);
        else
            host->files.texts.erase(name);
        host->frontend.markDirty(name);
    }
    catch (...)
    {
    }
}

extern "C" char* quarry_luau_check(Host* host, const char* name)
{
    return safely(
        [&]
        {
            std::string out;
            CheckResult found = host->frontend.check(name);
            for (const TypeError& error : found.errors)
                if (error.moduleName == name)
                    put(out, error, &host->files);
            for (const auto* list : {&found.lintResult.errors, &found.lintResult.warnings})
                for (const LintWarning& warning : *list)
                    put(out, "lint", warning.location, {LintWarning::getName(warning.code), warning.text});
            return out;
        });
}

extern "C" char* quarry_luau_complete(Host* host, const char* name, unsigned line, unsigned column)
{
    return safely(
        [&]
        {
            std::string out;
            host->frontend.check(name);
            auto found = autocomplete(host->frontend, name, Position{line, column}, [](auto...) { return std::nullopt; });
            for (const auto& [label, entry] : found.entryMap)
            {
                if (entry.wrongIndexType || label == kGeneratedAnonymousFunctionEntryName)
                    continue;
                out += clean(label);
                out += '\t';
                out += kind_of(entry);
                out += '\t';
                out += entry.typeCorrect == TypeCorrectKind::None ? '0' : '1';
                out += '\t';
                out += entry.parens == ParenthesesRecommendation::None ? "" : entry.parens == ParenthesesRecommendation::CursorInside ? "inside" : "after";
                out += '\t';
                if (entry.type)
                    out += clean(toString(follow(*entry.type)));
                out += '\n';
            }
            return out;
        });
}

extern "C" void quarry_luau_drop(char* words)
{
    free(words);
}
