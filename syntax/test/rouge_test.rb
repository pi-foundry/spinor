# Lex every example with the Rouge lexer; fail on any Error token.
# Run: ruby syntax/test/rouge_test.rb   (needs: gem install rouge)
require "rouge"
require_relative "../rouge/spine"

examples = Dir[File.join(__dir__, "../../examples/**/*.spn")].sort
bad = 0
examples.each do |path|
  errors = Rouge::Lexers::Spine.lex(File.read(path, encoding: "UTF-8")).select { |tok, _| tok == Rouge::Token::Tokens::Error }
  next if errors.empty?
  bad += 1
  puts "#{File.basename(path)}: #{errors.first(5).map(&:last).inspect}"
end
raise "Rouge: #{bad} file(s) with errors" if bad.positive?
lexer = Rouge::Lexer.find("spine")
raise "Rouge: tag spine not registered" unless lexer == Rouge::Lexers::Spine
html = Rouge::Formatters::HTML.new.format(lexer.lex("func main() { print(nil); return; }"))
raise "Rouge: unexpected output #{html}" unless html.include?('<span class="nf">main</span>') && html.include?('<span class="nb">print</span>')
puts "rouge: #{examples.size} examples ok"
