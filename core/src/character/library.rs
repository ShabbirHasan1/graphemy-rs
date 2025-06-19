use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::CharDefinition;

/// The character library contains the characters themselves as well as categorization information
#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct CharLibrary {
    library: HashMap<String, CharDefinition>,
    categories: HashMap<String, Vec<String>>,
    category_order: Vec<String>,
    uncategorized: Vec<String>,
}

impl From<HashMap<String, CharDefinition>> for CharLibrary {
    fn from(value: HashMap<String, CharDefinition>) -> Self {
        let mut characters: Vec<_> = value.keys().map(|charname| charname.clone()).collect();
        characters.sort();
        Self {
            library: value,
            categories: HashMap::new(),
            category_order: Vec::new(),
            uncategorized: characters,
        }
    }
}

impl CharLibrary {
    /// Adds a new uncategorized character, returning a previous character stored under the same name if one exists
    pub fn insert(&mut self, key: String, val: CharDefinition) -> Option<CharDefinition> {
        if !self.contains_key(&key) {
            self.uncategorized.push(key.clone());
        }
        self.library.insert(key, val)
    }

    /// Updates a character in place
    pub fn update(&mut self, key: &String, val: CharDefinition) {
        if let Some(old) = self.library.get_mut(key) {
            *old = val;
        } else {
            self.insert(key.clone(), val);
        }
    }

    /// Renames a character, optionally also updating it at the same time
    pub fn rename(&mut self, key: String, old_name: &String, val: Option<CharDefinition>) {
        let old = self.library.remove(old_name);
        match (old, val) {
            (Some(move_val), None) => {
                self.library.insert(key.clone(), move_val);
            }
            (_, Some(new_val)) => {
                self.library.insert(key.clone(), new_val);
            }
            _ => {}
        }
        self.categories
            .values_mut()
            .chain(std::iter::once(&mut self.uncategorized))
            .for_each(|cat| {
                cat.iter_mut().for_each(|chname| {
                    if *chname == *old_name {
                        *chname = key.clone()
                    }
                })
            });
    }

    /// Gets a character from the library
    pub fn get(&self, key: &String) -> Option<&CharDefinition> {
        self.library.get(key)
    }

    /// Returns `true` if a character with the given name exists in the library
    pub fn contains_key(&self, key: &String) -> bool {
        self.library.contains_key(key)
    }

    /// Removes a character and its listing in any category, returning the character if it exists
    pub fn remove(&mut self, key: &String) -> Option<CharDefinition> {
        self.uncategorized.retain(|name| *name != *key);
        self.categories
            .values_mut()
            .for_each(|cat| cat.retain(|name| *name != *key));
        self.library.remove(key)
    }

    /// Lists characters in all categories and uncategorized characters
    pub fn list(&self) -> (Vec<(&str, Vec<&str>)>, Vec<&str>) {
        (
            self.category_order
                .iter()
                .map(|name| {
                    (
                        name.as_str(),
                        self.categories
                            .get(name)
                            .unwrap()
                            .iter()
                            .map(|s| s.as_str())
                            .collect(),
                    )
                })
                .collect(),
            self.uncategorized.iter().map(|s| s.as_str()).collect(),
        )
    }

    /// Lists all categories
    pub fn categories(&self) -> Vec<&str> {
        self.category_order.iter().map(|s| s.as_str()).collect()
    }

    /// Adds a new category with the given name
    pub fn add_category(&mut self, name: String) {
        if name == "Uncategorized" {
            return;
        }
        if self.categories.contains_key(&name) {
            return;
        }
        self.categories.insert(name.clone(), Vec::new());
        self.category_order.push(name);
    }

    /// Deletes a category, moving all its characters to the uncategorized section
    pub fn remove_category(&mut self, name: &str) {
        if let Some(chars) = self.categories.get_mut(name) {
            chars.drain(0..).for_each(|ch| self.uncategorized.push(ch));
            self.category_order.retain(|c| *c != *name);
        }
        self.categories.remove(name);
    }

    /// Moves a category to a different index
    pub fn move_category(&mut self, name: &str, idx: usize) {
        if idx < self.category_order.len() {
            self.category_order.retain(|c| *c != *name);
            self.category_order.insert(idx, name.to_string());
        }
    }

    /// Moves a character to a different category, optionally to a specific index
    pub fn move_char(
        &mut self,
        ch_name: &str,
        old_cat: Option<&str>,
        new_cat: Option<&str>,
        idx: Option<usize>,
    ) {
        if let Some(old) = old_cat {
            self.categories
                .get_mut(old)
                .map(|chars| chars.retain(|ch| *ch != *ch_name));
        } else {
            self.uncategorized.retain(|ch| *ch != *ch_name);
        }
        if let Some(new) = new_cat {
            if let Some(cat) = self.categories.get_mut(new) {
                if let Some(i) = idx {
                    if i <= cat.len() {
                        cat.insert(i, ch_name.to_string());
                    } else {
                        cat.push(ch_name.to_string());
                    }
                } else {
                    cat.push(ch_name.to_string());
                }
            } else {
                self.uncategorized.push(ch_name.to_string());
            }
        } else {
            if let Some(i) = idx {
                if i <= self.uncategorized.len() {
                    self.uncategorized.insert(i, ch_name.to_string());
                } else {
                    self.uncategorized.push(ch_name.to_string());
                }
            } else {
                self.uncategorized.push(ch_name.to_string());
            }
        }
    }

    /// Repairs the category index by removing any entries not found in the character library and adding any characters not found
    /// in any category to the uncategorized section
    pub fn repair(&mut self) {
        // remove any entries in the category table that don't exist in the library
        self.categories
            .values_mut()
            .chain(std::iter::once(&mut self.uncategorized))
            .for_each(|cat| cat.retain(|chname| self.library.contains_key(chname)));
        // if any characters in the library are not listed in any category or in the uncategorized section, add them to uncategorized
        self.library.keys().for_each(|chname| {
            if !self
                .categories
                .values()
                .chain(std::iter::once(&self.uncategorized))
                .any(|cat| cat.contains(chname))
            {
                self.uncategorized.push(chname.clone())
            }
        });
    }

    /// Compiles any position expressions in characters in the library
    pub fn compile_expressions(&mut self) {
        for ch in self.library.values_mut() {
            ch.compile_expressions();
        }
    }
}
