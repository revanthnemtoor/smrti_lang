    fn parse_var_decl(&mut self) -> Statement {
        let token_kind = self.current_token.kind.clone();
        // let is_mutable = matches!(token_kind, TokenType::KeywordBhavatu | TokenType::KeywordMan);
        self.eat(token_kind);
        
        let name = match &self.current_token.kind {
            TokenType::Identifier(s) => s.clone(),
             _ => panic!("Expected variable name"),
        };
        self.eat(TokenType::Identifier("".to_string()));
        
        let typ = if self.current_token.kind == TokenType::Colon {
            self.eat(TokenType::Colon);
            self.parse_type()
        } else {
            Type::Infer
        };

        self.eat(TokenType::Equals);
        let value = self.parse_panini_sentence(&[TokenType::Purnaviram, TokenType::Semicolon]);
        if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
        else { self.eat(TokenType::Semicolon); }
        
        Statement::VarDecl { name, typ, value }
    }
